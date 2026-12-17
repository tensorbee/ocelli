//! The video source of the video worker, F-241 route A and AC21's third
//! module.
//!
//! Route A, decided by the operator on 2026-11-07, decodes through the
//! browser's WebCodecs `VideoDecoder` in the core worker. The stream is
//! demuxed in Rust by [`ocelli_codec::video::demux`], chunks are fed in
//! decode order from a random access point, and each output `VideoFrame`'s
//! planes are copied into a transient buffer the worker owns, then
//! synchronously into the core's bulk slot, and converted once by
//! [`ocelli_pixel::ColorTransform::map_video_planes`]. No `VideoFrame`
//! reaches the main thread, deviation D-32.
//!
//! This module holds the source's own state and every decision that is not
//! a call into the browser, so it is testable natively under the
//! `video-worker` feature. The web-sys glue is [`video_glue`], compiled only
//! for wasm32. The owned-input preparation and the operation-local outcome
//! compile beside it: on the host the native tests are their only callers,
//! and the glue is their only wasm caller.
//!
//! Frame N of a video is `table.samples()[N]`, the N-th sample of the
//! stream's own sample table in presentation order. It is never a time
//! multiplied by a frame rate. Chunks are stamped with the presentation
//! index in microseconds when they are queued, so the output frame's own
//! timestamp names the sample it belongs to and no reordering map is read
//! at decode time.

use std::fmt;

// The MPEG-2 decoder rides the `mpeg2-worker` feature, F-242's split. The
// plain video build names none of these, so no reachable symbol names the
// session and fat LTO strips the decoder from pkg-video.
#[cfg(feature = "mpeg2-worker")]
use ocelli_codec::video::mpeg2::colour::stream_colour;
#[cfg(feature = "mpeg2-worker")]
use ocelli_codec::video::mpeg2::output::{visible_i420, visible_luma};
#[cfg(feature = "mpeg2-worker")]
use ocelli_codec::video::mpeg2::picture::Frame;
#[cfg(feature = "mpeg2-worker")]
use ocelli_codec::video::mpeg2::session::Mpeg2Session;
use ocelli_codec::video::{
    SampleTable, VideoCodec, VideoContainer, codec_for_transfer_syntax, demux, sample_head,
};
use ocelli_pixel::{
    ColorTransform, DecodedLayout, DecodedPhotometric, DisplayScale, PhotometricInterpretation,
    PixelDataEncoding, PixelError, PlanarConfiguration, Rgb, SampleLayout, VideoColour,
    VideoPlanes, video_plane_layout, video_planes_from_copy,
};

pub use ocelli_pixel::VideoPlaneFormat as PlaneFormat;
// Repair R3: the plane ranges are named only by `slice_copy`, which the unit
// tests alone compile.
#[cfg(test)]
pub use ocelli_pixel::VideoPlaneRange as RangeUsz;

use ocelli_dicom::{
    PreparedVideoError, PreparedVideoInstance, VideoInstanceDeclarations, prepare_video_instance,
};

#[cfg(all(target_arch = "wasm32", feature = "video-worker"))]
mod video_glue;

/// F-241 checkpoint C3. The owned-input query packet parser and the CPU
/// query engine, promoted beside the video source: they compile wherever
/// this module compiles, so the video worker's shipping build carries the
/// accepted parser and engine and no test-only copy of either exists. The
/// wasm export and the ticket handling are [`video_glue`]'s and
/// [`video_query_readback`]'s.
#[cfg(all(feature = "video-worker", any(test, target_arch = "wasm32")))]
mod query;

/// The owned kind2 DICOMweb input adapter, the envelope parser and the
/// composition it drives. Concrete, no trait, and its only caller is
/// [`prepare_owned`]'s DICOMweb arm.
mod dicomweb_input;

/// F-239's largest admitted frame, `examples/folder-viewer/src/preview.rs`.
const MAX_PIXELS: u64 = 8_192 * 8_192;

/// The largest frame the library route converts, from the session's own bulk
/// ceiling. A converted frame is three `f32` samples per pixel, so the
/// ceiling of [`crate::session::MAX_BULK_BYTES`] admits 64 MiB / 12 bytes
/// worth of pixels. A frame above [`MAX_PIXELS`] is refused by the same
/// name, and a frame between the two ceilings is refused because its
/// converted bytes would not fit one bulk slot.
const MAX_CONVERTED_PIXELS: u64 =
    crate::session::MAX_BULK_BYTES as u64 / (3 * core::mem::size_of::<f32>() as u64);

/// Why the video source could not serve a frame. Every refusal names its
/// reason as a sentence a page can show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VideoRefusal {
    /// The transfer syntax is not one of the sixteen video ones.
    NotVideoTransferSyntax,
    /// The demuxer refused the stream, with the structure it named.
    Demux(&'static str),
    /// MPEG-2 has no WebCodecs registration, so the plain build does not
    /// decode it: the open says to reopen the stream with the MPEG-2
    /// module. The mpeg2 build's variant carries the decoder's own reason,
    /// a [`VideoError`] structure name or a named invariant, the plan's
    /// section 2.
    #[cfg(not(feature = "mpeg2-worker"))]
    Mpeg2,
    /// MPEG-2 was refused by the Rust decoder or the open, with the
    /// structure or rule it named, the plan's section 2.
    #[cfg(feature = "mpeg2-worker")]
    Mpeg2(&'static str),
    /// The stream's coded size is above the frame bound.
    CodedSize,
    /// The stream signals a colour description outside the set item 6 names.
    Colour(&'static str),
    /// Bits Stored disagrees with the decoded planes' depth.
    BitsStored {
        /// Bits Stored as the data set carries it.
        bits_stored: u16,
        /// The depth of the decoder's own output.
        depth: u16,
    },
    /// The decoder reported a format outside `I420`, `NV12` and `I420P10`.
    Format,
    /// The browser reports no decoder for the stream's configuration.
    Unsupported,
    /// The decoder failed, with its own sentence.
    Decoder(String),
    /// The frame index is outside the sample table.
    OutOfRange,
    /// The stream has no random access point at or before the frame, so no
    /// decode can start.
    NoRandomAccess,
    /// The stream does not repeat its parameter sets in-band, so a decode
    /// cannot start at the frame's random access point in a container
    /// whose description carries no sequence parameter set, R20.
    NoParameterSets,
    /// The outstanding bulk bytes did not match the open request, so there
    /// is no stream to open.
    Ticket,
    /// Another frame's copy still holds the one bulk slot, so this frame
    /// has no buffer for its own.
    Busy,
    /// The decoder produced the frame but the session refused the commit.
    Commit,
    /// A later show superseded this one before its frame arrived.
    Superseded,
    /// The video was released before this show's frame arrived.
    Released,
    /// The frame is a RASL leading picture that its own random access point
    /// drops, and no earlier random access point lets a decode keep it.
    NoStartBeforeRasl,
    /// The decoder was flushed and emitted no frame for the target.
    NoOutput,
    /// A Part 10 instance input was refused by the native provider, with
    /// the provider's own patient-safe class sentence, PS3.5 8.2 and A.4.
    /// The sentence carries a parse, projection, extraction, attribute or
    /// layout class and never input bytes, an attribute value, an instance
    /// identifier or an upstream debug dump.
    Instance(String),
    /// The queried frame is not the committed visible frame: the
    /// selection has moved, or nothing matching the request's epoch and
    /// index is committed, or the stored samples do not match the
    /// committed geometry, so there are no samples to read.
    QueryUnavailable,
    /// The query's point or region is not a valid selection on the
    /// committed frame: an out-of-grid point, a nonfinite selected
    /// sample, an empty or self-crossing region, or geometry the
    /// providers refuse.
    InvalidQuery,
    /// The query's shape or work exceeds the limits this build evaluates.
    QueryLimit,
    /// The query's scratch reservation was refused, so no result was
    /// built and nothing else changed.
    QueryAllocation,
}

impl fmt::Display for VideoRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotVideoTransferSyntax => {
                f.write_str("the transfer syntax is not a video syntax the stream route serves")
            }
            Self::Demux(structure) => write!(f, "the video was not demuxed, the {structure}"),
            #[cfg(not(feature = "mpeg2-worker"))]
            Self::Mpeg2 => f.write_str(
                "MPEG-2 video is not decoded in this build, reopen the \
                 stream with the MPEG-2 module",
            ),
            #[cfg(feature = "mpeg2-worker")]
            Self::Mpeg2(name) => write!(f, "the MPEG-2 module refused {name}"),
            Self::CodedSize => {
                f.write_str("the video's coded size is above the largest frame this build converts")
            }
            Self::Colour(reason) => {
                write!(f, "the video's colour description was refused: {reason}")
            }
            Self::BitsStored { bits_stored, depth } => write!(
                f,
                "Bits Stored {bits_stored} disagrees with the {depth}-bit output from the decoder"
            ),
            Self::Format => f.write_str(
                "the decoder produced a pixel format outside I420, NV12 and I420P10, which \
                 this build converts",
            ),
            Self::Unsupported => {
                f.write_str("the browser reports no decoder for this video's configuration")
            }
            Self::Decoder(reason) => write!(f, "the video decoder failed: {reason}"),
            Self::OutOfRange => f.write_str("the frame index is outside the stream's sample table"),
            Self::NoRandomAccess => f.write_str(
                "the stream has no random access point at or before the frame, so no decode \
                 can start",
            ),
            Self::NoParameterSets => f.write_str(
                "the stream does not repeat its parameter sets in-band, so a decode cannot \
                 start at the frame's random access point",
            ),
            Self::Ticket => f.write_str(
                "the outstanding bulk bytes did not match the open request, so there is no \
                 stream to open",
            ),
            Self::Busy => f.write_str(
                "another frame's copy still holds the video's one buffer, so this frame has \
                 none",
            ),
            Self::Commit => f.write_str("the frame was decoded but the session refused the commit"),
            Self::Superseded => f.write_str("a later frame was requested before this one arrived"),
            Self::Released => f.write_str("the video was released before this frame arrived"),
            Self::NoStartBeforeRasl => f.write_str(
                "the frame is a RASL leading picture that its own random access point drops, \
                 and no earlier random access point lets a decode keep it",
            ),
            Self::NoOutput => {
                f.write_str("the decoder was flushed and produced no output for the frame")
            }
            Self::Instance(reason) => write!(f, "the Part 10 instance was refused: {reason}"),
            Self::QueryUnavailable => f.write_str(
                "the queried frame is not the committed visible frame, so there are no \
                 samples to read",
            ),
            Self::InvalidQuery => f.write_str(
                "the query's point or region is not a valid selection on the committed \
                 frame",
            ),
            Self::QueryLimit => {
                f.write_str("the query's shape or work exceeds the limits this build evaluates")
            }
            Self::QueryAllocation => {
                f.write_str("the query's scratch reservation was refused, so no result was built")
            }
        }
    }
}

impl VideoRefusal {
    /// The stable code the exported refusal carries, so a shell can branch
    /// without matching sentences.
    #[must_use]
    pub const fn code(&self) -> u32 {
        match self {
            Self::NotVideoTransferSyntax => 1,
            Self::Demux(_) => 2,
            #[cfg(not(feature = "mpeg2-worker"))]
            Self::Mpeg2 => 3,
            #[cfg(feature = "mpeg2-worker")]
            Self::Mpeg2(_) => 3,
            Self::CodedSize => 4,
            Self::Colour(_) => 5,
            Self::BitsStored { .. } => 6,
            Self::Format => 7,
            Self::Unsupported => 8,
            Self::Decoder(_) => 9,
            Self::OutOfRange => 10,
            Self::NoRandomAccess => 11,
            Self::NoParameterSets => 12,
            Self::Ticket => 13,
            Self::Busy => 14,
            Self::Commit => 15,
            Self::Superseded => 16,
            Self::Released => 17,
            Self::NoStartBeforeRasl => 18,
            Self::NoOutput => 19,
            Self::Instance(_) => 20,
            Self::QueryUnavailable => 21,
            Self::InvalidQuery => 22,
            Self::QueryLimit => 23,
            Self::QueryAllocation => 24,
        }
    }
}

/// HEVC Main 10, PS3.5 8.2.11, whose declarations are Bits Allocated 16,
/// Bits Stored 10, High Bit 9. The disagreement record's expected Bits
/// Allocated reads this syntax, and no decoded depth is inferred from it.
const HEVC_MAIN_10: &str = "1.2.840.10008.1.2.4.108";

/// The selected input of one owned open, AC24's discriminated union in its
/// native form. A raw stream keeps the compatibility uid and bitsStored
/// auxiliaries, an instance carries neither and is parsed for its own, and
/// a DICOMweb envelope carries neither and carries its own identity in the
/// bounded context.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OwnedInput {
    /// A raw encoded stream, opened under the caller's uid and Bits Stored.
    Raw {
        /// The transfer syntax UID the raw stream is opened under.
        uid: String,
        /// Bits Stored the raw stream is opened under.
        bits_stored: u16,
    },
    /// An encoded Part 10 instance, parsed by the one native provider.
    Instance,
    /// An owned kind2 DICOMweb envelope, whose header and bounded context
    /// select the representation and the requested identity and whose body
    /// is the complete raw response.
    Dicomweb,
}

/// The refusal one native provider error names, PS3.5 8.2 and A.4. A
/// recognised still-image syntax keeps the existing NotVideo refusal and
/// the photometric policy keeps the existing colour refusal, and every
/// parse, projection, extraction, attribute and layout class is the named
/// Instance refusal. The provider's own sentences are static and carry no
/// input bytes, attribute value or instance identifier, so the sentence is
/// copied as it is.
#[must_use]
pub fn instance_refusal(error: &PreparedVideoError) -> VideoRefusal {
    match error {
        PreparedVideoError::NotVideoTransferSyntax => VideoRefusal::NotVideoTransferSyntax,
        PreparedVideoError::Photometric => {
            VideoRefusal::Colour("the photometric interpretation was refused by the video policy")
        }
        other => VideoRefusal::Instance(other.to_string()),
    }
}

/// Open one prepared instance's stream through the same source path every
/// input takes, recording its own declarations for the disagreement checks.
/// The UID and Bits Stored are the parsed object's own, so a caller's
/// auxiliaries cannot override the body.
///
/// # Errors
///
/// [`VideoRefusal`] naming why the prepared stream cannot serve a decode.
pub fn open_instance(prepared: PreparedVideoInstance) -> Result<VideoSource, VideoRefusal> {
    let uid = prepared.transfer_syntax_uid();
    let bits_stored = prepared.bits_stored();
    let declared = prepared.declarations();
    VideoSource::open_with_declarations(prepared.into_stream(), uid, bits_stored, Some(declared))
}

/// The one preparation both entries share, AC24 step 2: a raw input enters
/// the existing stream path, an instance enters the one native provider
/// whose composition is parse, project, extract and check declarations.
/// Neither route re-derives the other's policy, and neither stamps an
/// intent here, because the intent belongs to the transaction that claimed
/// the bytes.
///
/// # Errors
///
/// [`VideoRefusal`] naming why the owned input cannot serve a decode.
pub fn prepare_owned(bytes: Vec<u8>, input: &OwnedInput) -> Result<VideoSource, VideoRefusal> {
    match input {
        OwnedInput::Raw { uid, bits_stored } => VideoSource::open(bytes, uid, *bits_stored),
        OwnedInput::Instance => {
            match prepare_video_instance(&bytes, crate::session::MAX_BULK_BYTES as usize) {
                Ok(prepared) => open_instance(prepared),
                Err(error) => Err(instance_refusal(&error)),
            }
        }
        OwnedInput::Dicomweb => {
            let prepared = dicomweb_input::prepare_dicomweb(&bytes)?;
            open_instance(prepared)
        }
    }
}

/// The private input kind of the five-argument owned open, routed to its
/// [`OwnedInput`]. The glue is this function's wasm caller and the native
/// tests are its host caller, so the routing is one body in one place.
/// Kind 0 keeps the compatibility auxiliaries, kinds 1 and 2 refuse any
/// auxiliary, because the instance body and the DICOMweb envelope each
/// supply their own identity, and any other kind is the named Instance
/// refusal.
///
/// # Errors
///
/// [`VideoRefusal::Instance`] for an auxiliary on kinds 1 and 2 and for an
/// unknown kind.
pub fn owned_input_of_kind(
    kind: u32,
    uid: String,
    bits_stored: u32,
) -> Result<OwnedInput, VideoRefusal> {
    match kind {
        0 => Ok(OwnedInput::Raw {
            uid,
            bits_stored: u16::try_from(bits_stored).unwrap_or(0),
        }),
        // The instance route takes no auxiliaries: the parsed body
        // supplies the actual UID and Bits Stored, and the
        // auxiliary values are never authority over it.
        1 if uid.is_empty() && bits_stored == 0 => Ok(OwnedInput::Instance),
        1 => Err(VideoRefusal::Instance(
            "a Part 10 input carries no uid and no bitsStored auxiliaries, the body \
             supplies its own"
                .to_owned(),
        )),
        // The DICOMweb route takes no auxiliaries either: the bounded
        // context supplies the requested identity, and an auxiliary value
        // is never authority over the body.
        2 if uid.is_empty() && bits_stored == 0 => Ok(OwnedInput::Dicomweb),
        2 => Err(VideoRefusal::Instance(
            "a DICOMweb input carries no uid and no bitsStored auxiliaries, the \
             envelope supplies the identity"
                .to_owned(),
        )),
        _ => Err(VideoRefusal::Instance(
            "the video input kind is not 0 for a raw stream, 1 for a Part 10 \
             instance, or 2 for a DICOMweb response"
                .to_owned(),
        )),
    }
}

/// The owned-claim transaction of AC24 step 1, native-testable beside the
/// session and the one intent cell the glue holds. The caller passes its
/// own `Session` and its own intent counter, so the transaction has no
/// globals of its own and the production wrapper below runs this exact
/// body. The law:
///
/// 1. A foreign or missing ticket refuses without consuming the slot and
///    without advancing the intent, so it has neither the authority to
///    steal another request's bytes nor to supersede a pending candidate.
/// 2. An owned ticket takes the vector exactly once, then stamps the
///    intent BEFORE any validation, wrapping with zero mapped to one so
///    the count never reads as the no-intent sentinel. A length mismatch
///    has already consumed the vector and advanced the intent when it
///    refuses, which retires an older pending candidate and keeps the
///    last accepted source.
/// 3. The claim is replay-safe: the ticket is gone after one claim, so a
///    second call with the same ticket refuses without advancing.
///
/// The glue is the wasm caller and the tests below are the host caller,
/// so the definition compiles exactly where one of them does.
#[cfg(any(target_arch = "wasm32", test))]
pub fn claim_owned_bytes(
    session: &mut crate::session::Session,
    intent: &std::cell::Cell<u64>,
    ticket: u32,
    len: u32,
) -> Result<Vec<u8>, VideoRefusal> {
    let taken = session.take_bulk(ticket);
    let Some(bytes) = taken else {
        return Err(VideoRefusal::Ticket);
    };
    let next = intent.get().wrapping_add(1);
    intent.set(if next == 0 { 1 } else { next });
    if usize::try_from(len).ok() != Some(bytes.len()) {
        return Err(VideoRefusal::Ticket);
    }
    Ok(bytes)
}

/// The tri-state outcome of resolving the actual VIDEO source before a
/// query, F-241 checkpoint C3. The wasm wrapper resolves it from the
/// actual `VIDEO` slot's own try-borrow and the native tests pass each
/// variant to the same shared body, so the qualification is the body's
/// own and there is no second modelled wrapper.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VideoQuerySource {
    /// A try-borrow was refused: the session or the video slot is busy.
    /// The whole query is the global prefix 14, before any ticket is
    /// consumed, any state is read and any intent is touched.
    Busy,
    /// No source is open. Every record is refused per row as released 17
    /// by the engine's own lifecycle.
    Absent,
    /// The open source's accepted stack epoch, an opaque equality
    /// identity the engine compares against each record's own.
    Epoch(u32),
}

/// The concrete synchronous video query adapter body, F-241 checkpoint C3.
///
/// This is THE body: the actual wasm export in [`video_glue`] runs this
/// exact function against the worker's actual session, actual VIDEO slot
/// and actual open-intent cell, and the native tests below run the same
/// body against a real `Session` with a real bulk alloc, stack install,
/// scroll and commit, passing each [`VideoQuerySource`] variant. There is
/// no separate modelled test implementation.
///
/// The law, in order:
///
/// 1. **Busy precedes every ticket and parse.** [`VideoQuerySource::Busy`]
///    means a try-borrow was itself refused, and the whole call is the
///    global prefix 14 without consuming any ticket, whoever owns it,
///    and without reading or writing the open intent. A busy session
///    cannot panic the caller's own `RefCell` borrow or steal another
///    owner's bulk.
/// 2. **Ticket and ownership precede every parse and evaluation.** The
///    bytes arrive through `Session::take_bulk`, which consumes an owned
///    ticket exactly once and leaves a foreign or missing ticket's slot,
///    whoever owns it, untouched. A length mismatch on an owned ticket
///    has already consumed that ticket's own slot when it refuses, the
///    same bulk discipline every consumer keeps. Both refuse with the
///    global pre-parse prefix 13. The intent cell is the caller's open
///    intent, passed so the non-supersession contract is checkable, and
///    the body never reads or writes it: a query never claims, never
///    stamps `OPEN_INTENT` and never retires a pending candidate, which
///    [`claim_owned_bytes`] would do.
/// 3. **The evaluation context borrows the ACTUAL committed state.** The
///    active epoch is [`VideoQuerySource::Epoch`], the VIDEO source's
///    accepted stack epoch, an opaque equality identity;
///    [`VideoQuerySource::Absent`] means the source is released or
///    absent, refused per row as 17. The committed frame is
///    `Session::has_committed_video_frame(selected, active_epoch)`, the
///    session's own qualification of the current selected frame, never
///    the decoder's shown history and never a canvas index. The samples
///    are the session's committed `Stored` f32 triples, borrowed flat,
///    never copied, re-decoded or re-converted.
/// 4. **Evaluation is the accepted engine.** The consumed packet moves
///    into [`query::query_engine::evaluate_query`] unchanged, which
///    keeps the per-record lifecycle precedence 17/16/21/21/22/23 and
///    the global 24, funds its own result first and mutates nothing
///    behind the borrowed context.
///
/// The returned bytes are the binary readback envelope: the busy and
/// pre-parse ticket refusals carry the 12-byte prefix alone with no rows,
/// and every lifecycle refusal is its own per-record row. No refusal here
/// overwrites the global `video_error` or settles a show: the body
/// touches no refusal slot, no wait and no decoder.
///
/// [`claim_owned_bytes`]: fn@claim_owned_bytes
/// [`video_glue`]: self@video_glue
#[cfg(any(target_arch = "wasm32", test))]
pub fn video_query_readback(
    session: &mut crate::session::Session,
    source: VideoQuerySource,
    intent: &std::cell::Cell<u64>,
    ticket: u32,
    len: u32,
) -> Vec<u8> {
    // 1. Busy, before any ticket. Nothing else about this call runs.
    let active_epoch = match source {
        VideoQuerySource::Busy => {
            return query::query_engine::global_refusal(VideoRefusal::Busy.code());
        }
        VideoQuerySource::Absent => None,
        VideoQuerySource::Epoch(epoch) => Some(epoch),
    };
    video_query_committed(session, active_epoch, intent, ticket, len)
}

/// The ticket, qualification and engine half of the shared body, reached
/// only after busy was resolved. `active_epoch` of `None` is an absent or
/// released source, refused per row as 17 by the engine's own lifecycle.
#[cfg(any(target_arch = "wasm32", test))]
fn video_query_committed(
    session: &mut crate::session::Session,
    active_epoch: Option<u32>,
    _intent: &std::cell::Cell<u64>,
    ticket: u32,
    len: u32,
) -> Vec<u8> {
    // 2. The ticket. A foreign, missing or already-reused ticket refuses
    //    with the global pre-parse prefix and leaves every other owner's
    //    slot and the open intent exactly as they were.
    let Some(bytes) = session.take_bulk(ticket) else {
        return query::query_engine::global_refusal(VideoRefusal::Ticket.code());
    };
    // 3. An owned ticket whose declared length disagrees is consumed once
    //    and refuses, keeping the last accepted source.
    if usize::try_from(len).ok() != Some(bytes.len()) {
        return query::query_engine::global_refusal(VideoRefusal::Ticket.code());
    }
    // 4. The context over the ACTUAL committed state. A released or
    //    replaced source is `released`, which the engine refuses per row
    //    as 17; a selection whose matching frame is not committed is
    //    absent, refused per row as 21. Nothing here decodes, scrolls,
    //    shows or clears.
    let selected = session.viewport().scroll().index();
    let committed = selected
        .filter(|index| session.has_committed_video_frame(*index, active_epoch.unwrap_or(0)));
    let (width, height) = session
        .last_meta()
        .map_or((0, 0), |meta| (meta.columns, meta.rows));
    let context = query::query_engine::PointQueryContext {
        released: active_epoch.is_none(),
        active_epoch,
        committed_frame: committed,
        width,
        height,
        samples: session.stored_samples(),
    };
    query::query_engine::evaluate_query(bytes, &context, None)
}

/// The operation-local outcome of one owned open, AC24's local result. The
/// worker serializes this once and settles its Promise from it, and never
/// reconstructs the operation from the global `video_error` or
/// `video_metadata` exports after an await, which a newer operation may
/// already have changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoOutcome {
    /// Whether the candidate was accepted and installed.
    accepted: bool,
    /// The stable refusal code, 0 on success.
    code: u32,
    /// The safe refusal sentence, absent on success.
    sentence: Option<String>,
    /// The accepted source's actual stack epoch, an opaque equality
    /// identity the session advances by wrapping addition mapping zero to
    /// one. Zero on a refusal, which accepts nothing.
    epoch: u32,
    /// The accepted source's own metadata JSON, empty on a refusal.
    metadata: Vec<u8>,
}

impl VideoOutcome {
    /// The outcome of an accepted, installed source.
    #[must_use]
    pub fn accepted(epoch: u32, metadata: Vec<u8>) -> Self {
        Self {
            accepted: true,
            code: 0,
            sentence: None,
            epoch,
            metadata,
        }
    }

    /// The outcome of a refused candidate, which accepts nothing and so
    /// carries no epoch and no metadata.
    #[must_use]
    pub fn refused(code: u32, sentence: String) -> Self {
        Self {
            accepted: false,
            code,
            sentence: Some(sentence),
            epoch: 0,
            metadata: Vec::new(),
        }
    }

    /// The stable code the outcome carries, 0 on success.
    #[cfg(test)]
    const fn code(&self) -> u32 {
        self.code
    }

    /// The outcome as UTF-8 JSON: accepted, code, an optional safe error
    /// sentence, and on success the actual epoch beside the accepted
    /// source's own metadata object. These bytes are status, not pixel data
    /// and not a DICOM metadata mirror. The sentence is escaped, the
    /// metadata is this build's own generated JSON and is written verbatim.
    #[must_use]
    pub fn to_json(&self) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(b"{\"accepted\":");
        out.extend_from_slice(if self.accepted { b"true" } else { b"false" });
        out.extend_from_slice(b",\"code\":");
        push_number(&mut out, u64::from(self.code));
        if let Some(sentence) = &self.sentence {
            out.extend_from_slice(b",\"error\":");
            push_json_string(&mut out, sentence);
        }
        if self.accepted {
            out.extend_from_slice(b",\"epoch\":");
            push_number(&mut out, u64::from(self.epoch));
            out.extend_from_slice(b",\"metadata\":");
            out.extend_from_slice(&self.metadata);
        }
        out.push(b'}');
        out
    }
}

/// One private Folder show's own settlement, never a global last-error read.
#[cfg(any(test, all(target_arch = "wasm32", feature = "video-worker")))]
fn folder_show_outcome(outcome: Result<(), VideoRefusal>) -> Vec<u8> {
    let mut out = Vec::new();
    match outcome {
        Ok(()) => out.extend_from_slice(b"{\"accepted\":true,\"code\":0}"),
        Err(refusal) => {
            out.extend_from_slice(b"{\"accepted\":false,\"code\":");
            push_number(&mut out, u64::from(refusal.code()));
            out.extend_from_slice(b",\"error\":");
            push_json_string(&mut out, &refusal.to_string());
            out.push(b'}');
        }
    }
    out
}

/// One JSON string, escaped for the quote, the backslash and the control
/// characters, so a decoder's own sentence cannot break the result's shape.
fn push_json_string(out: &mut Vec<u8>, value: &str) {
    out.push(b'"');
    for byte in value.bytes() {
        match byte {
            b'"' => out.extend_from_slice(b"\\\""),
            b'\\' => out.extend_from_slice(b"\\\\"),
            0x00..=0x1f => {
                // The two hex digits of the byte's own code point, matched
                // whole so no cast and no index sits in the escape.
                let digit = |nibble: u32| match nibble {
                    0 => b'0',
                    1 => b'1',
                    2 => b'2',
                    3 => b'3',
                    4 => b'4',
                    5 => b'5',
                    6 => b'6',
                    7 => b'7',
                    8 => b'8',
                    9 => b'9',
                    10 => b'a',
                    11 => b'b',
                    12 => b'c',
                    13 => b'd',
                    14 => b'e',
                    _ => b'f',
                };
                out.extend_from_slice(b"\\u00");
                out.push(digit(u32::from(byte >> 4)));
                out.push(digit(u32::from(byte & 0x0f)));
            }
            other => out.push(other),
        }
    }
    out.push(b'"');
}

/// One declaration that disagrees with the stream or the syntax, PS3.5
/// 8.2.7 to 8.2.11. The record carries the field's name, the declared
/// number, the expected number and the basis, and nothing else: no DICOM
/// identity, no arbitrary attribute and no decoded depth.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Disagreement {
    /// The field's own name.
    field: &'static str,
    /// The number the data set declared.
    declared: u64,
    /// The number the stream or the syntax leads one to expect.
    expected: u64,
    /// `stream` when the expectation is the demuxed stream's own fact,
    /// `syntax` when it is the transfer syntax's declaration.
    basis: &'static str,
}

/// The narrow disagreement records of one instance open, PS3.5 8.2.7 to
/// 8.2.11. Rows, Columns and Number of Frames compare the declared value
/// with the stream's visible extent and sample count, basis `stream`, width
/// against Columns and height against Rows. Planar Configuration 0 and Bits
/// Allocated 8 or 16 are the applicable transfer syntax's declaration,
/// basis `syntax`. A mismatch is a diagnostic: the stream stays
/// authoritative, the existing Bits Stored refusal 6 keeps the actual
/// decoded depth as its separate policy, and no admission gate is added.
fn disagreement_records(
    declared: &VideoInstanceDeclarations,
    expected_bits_allocated: u16,
    config: &ocelli_codec::video::CodecConfig,
    samples: usize,
) -> Vec<Disagreement> {
    let mut records = Vec::new();
    let mut record =
        |field: &'static str, declared_value: u64, expected: u64, basis: &'static str| {
            if declared_value != expected {
                records.push(Disagreement {
                    field,
                    declared: declared_value,
                    expected,
                    basis,
                });
            }
        };
    record(
        "rows",
        u64::from(declared.rows),
        u64::from(config.visible_size.height),
        "stream",
    );
    record(
        "columns",
        u64::from(declared.columns),
        u64::from(config.visible_size.width),
        "stream",
    );
    record(
        "numberOfFrames",
        u64::from(declared.number_of_frames),
        samples_as_u64(samples),
        "stream",
    );
    if let Some(planar) = declared.planar_configuration {
        record("planarConfiguration", u64::from(planar), 0, "syntax");
    }
    record(
        "bitsAllocated",
        u64::from(declared.bits_allocated),
        u64::from(expected_bits_allocated),
        "syntax",
    );
    records
}

/// One instance's declarations, beside the Bits Allocated its own transfer
/// syntax declares, PS3.5 8.2.8 and 8.2.11. The pair rides the source so
/// the metadata's disagreement records read both from one place.
#[derive(Debug, Clone, Copy)]
struct InstanceDeclarations {
    /// The declarations the parsed object carried.
    declared: VideoInstanceDeclarations,
    /// Bits Allocated the transfer syntax declares, 8 or 16.
    bits_allocated: u16,
}

/// The chunk type an `EncodedVideoChunk` is queued with.
///
/// Mirrors `EncodedVideoChunkType` without naming a web-sys type here, so
/// the pure module stays native-testable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChunkType {
    /// The chunk starts a decode.
    Key,
    /// The chunk needs earlier chunks of its group of pictures.
    Delta,
}

/// What [`VideoSource::plan`] tells the glue to do next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Plan {
    /// The random access point the decode descends from.
    pub random_access: usize,
    /// The first decode index to queue. A continuation queues from one past
    /// everything already handed to the decoder, so it can be past
    /// `through_decode_index` when the target's chunks are all queued and
    /// only its output is owed.
    pub from_decode_index: usize,
    /// The last decode index to queue: the first one after which a decoder
    /// that reorders by the stream's own depth emits the target, D3.
    pub through_decode_index: usize,
    /// Whether the decoder must be reset before queuing, because its state
    /// descends from a different random access point or the target's frame
    /// was already emitted and closed.
    pub reset: bool,
    /// Whether the decoder must be flushed after the span: because the
    /// target is among the last frames of the table, which a reordering
    /// decoder emits only when flushed, or because a picture that discards
    /// the waiting follows: the H.264 C.4.4 flag 1 IDR, the HEVC IDR or BLA
    /// whose slice header carries the flag 1, 7.3.6.1, or the CRA whose
    /// `NoRaslOutputFlag` 1 C.5.2.2 makes the discard, R18 and R11.
    pub flush: bool,
}

impl Plan {
    /// The decode indices this plan queues, empty when everything the
    /// target needs is already queued.
    #[must_use]
    pub fn span(&self) -> core::ops::RangeInclusive<usize> {
        self.from_decode_index..=self.through_decode_index
    }
}

/// The decode state the plan advances, D3.
///
/// `fed_through` is the highest decode index handed to `decode` since the
/// state's reset, so a continuation never queues a chunk twice.
/// `random_access` is the random access point the decoder's own state
/// descends from, the last start point of the span it consumed.
/// `started_at` is the feed's own start since the last reset, which a
/// fed-through continuation may not reach before, R15. `last_output` is
/// the highest presentation index the decoder has emitted since that reset
/// and is advanced only from the output callback, through
/// [`VideoSource::note_output`], because `decodeQueueSize` reaching zero
/// means the chunk was handed to the codec and says nothing about output. A
/// non-monotone emission causes only a needless reset, never a wrong frame,
/// because the copy matches the exact presentation index.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct FeedState {
    random_access: usize,
    started_at: usize,
    fed_through: usize,
    last_output: Option<usize>,
}

/// One video source of one worker. One decoder per open stream, D5.
#[derive(Debug)]
pub struct VideoSource {
    /// The stream, which MP4, Annex B and MPEG-2 sample ranges point into.
    stream: Vec<u8>,
    table: SampleTable,
    /// The codec the transfer syntax named, for the sample scans the seek
    /// rule makes.
    codec: VideoCodec,
    /// `decode_to_presentation[d]` is the presentation index of decode
    /// position d. One `u32` per sample, built once at open, so a plan never
    /// scans the table. For the 2^21 sample bound that is 8 MiB, beside a
    /// stream the session already holds.
    decode_to_presentation: Vec<u32>,
    /// The picture facts of every decode position, [`HEAD_STARTS`],
    /// [`HEAD_RASL`], [`HEAD_CRA`], [`HEAD_DISCARDS_PRIOR`] and
    /// [`HEAD_EOS_CRA`], one byte per sample read once at open from the
    /// sample's own NAL units and the table's own picture facts.
    heads: Vec<u8>,
    /// The decoder's output window the plan models: the sample table's own
    /// measured reorder depth, which is exact for this stream, raised to
    /// the stream's signalled VUI or SPS bound when one is present, and
    /// raised again by a backstop flush that emitted its target, never
    /// past [`MAX_DPB_FRAMES`].
    reorder_depth: usize,
    state: Option<FeedState>,
    transform: ColorTransform,
    /// Bits Stored as the data set carries it, checked against the decoder's
    /// own depth at the first frame, PS3.5 8.2.8.
    bits_stored: u16,
    /// The declarations of an instance input, `None` for a raw open. They
    /// gate nothing: the metadata reads them for the disagreement records.
    instance: Option<InstanceDeclarations>,
    /// The Rust MPEG-2 session of an MPEG-2 source, opened by `open` so
    /// `decode_rust` decodes the samples. `None` for H.264 and HEVC. The
    /// field is cfg-gated out of the plain video build entirely, so its
    /// struct layout is the shape pkg-video recorded.
    #[cfg(feature = "mpeg2-worker")]
    mpeg2: Option<Box<Mpeg2Session>>,
    /// The frame the session decodes into, reused across samples.
    #[cfg(feature = "mpeg2-worker")]
    mpeg2_frame: Frame,
}

/// A decode may start at the picture, the stream's own IRAP or IDR rule.
const HEAD_STARTS: u8 = 1;
/// The picture is an HEVC RASL leading picture.
const HEAD_RASL: u8 = 2;
/// The picture is an HEVC CRA.
const HEAD_CRA: u8 = 4;
/// The picture discards the pictures waiting before it when decoded
/// mid-sequence: an H.264 IDR whose `no_output_of_prior_pics_flag` is 1,
/// C.4.4, an HEVC IDR or BLA whose slice header carries the flag 1,
/// 7.3.6.1, or an HEVC CRA with `NoRaslOutputFlag` 1, which C.5.2.2 makes
/// `NoOutputOfPriorPicsFlag` 1 whatever the header says.
const HEAD_DISCARDS_PRIOR: u8 = 8;
/// The picture is an HEVC CRA that follows an end of sequence NAL unit, so
/// its `NoRaslOutputFlag` is 1, H.265 8.1.3, and its RASL leading pictures
/// are dropped in every decode, like a BLA's.
const HEAD_EOS_CRA: u8 = 16;

impl VideoSource {
    /// Open a video source over `stream`, whose transfer syntax is `uid` and
    /// whose Bits Stored is `bits_stored`.
    ///
    /// # Errors
    ///
    /// [`VideoRefusal`] naming why the source cannot be used.
    pub fn open(stream: Vec<u8>, uid: &str, bits_stored: u16) -> Result<Self, VideoRefusal> {
        Self::open_with_declarations(stream, uid, bits_stored, None)
    }

    /// Open a video source over `stream` as above, recording the parsed
    /// instance's own declarations when the input was a Part 10 instance.
    /// The declarations never gate admission and never reinterpret the
    /// stream, PS3.5 8.2.8: they are read back as the metadata's narrow
    /// disagreement records, which a raw open has none of.
    ///
    /// # Errors
    ///
    /// [`VideoRefusal`] naming why the source cannot be used.
    pub fn open_with_declarations(
        stream: Vec<u8>,
        uid: &str,
        bits_stored: u16,
        declarations: Option<VideoInstanceDeclarations>,
    ) -> Result<Self, VideoRefusal> {
        let Some(codec) = codec_for_transfer_syntax(uid) else {
            return Err(VideoRefusal::NotVideoTransferSyntax);
        };
        // MPEG-2 demuxes, but nothing in this build decodes it: the open
        // says to reopen the stream with the MPEG-2 module. Plain video
        // build only: the mpeg2 build's seam opens the session after the
        // demux instead.
        #[cfg(not(feature = "mpeg2-worker"))]
        if codec == VideoCodec::Mpeg2 {
            return Err(VideoRefusal::Mpeg2);
        }
        let table =
            demux(&stream, codec).map_err(|error| VideoRefusal::Demux(error.structure_name()))?;
        let config = table.codec_config();
        let pixels = u64::from(config.visible_size.width) * u64::from(config.visible_size.height);
        if pixels > MAX_PIXELS || pixels > MAX_CONVERTED_PIXELS {
            return Err(VideoRefusal::CodedSize);
        }
        // The mpeg2 build's side of the seam, where the 7d probe opened
        // the session. The session opens here so `decode_rust` decodes the
        // samples, and its refusals carry the structure the decoder named.
        #[cfg(feature = "mpeg2-worker")]
        let mpeg2 = Self::open_mpeg2(codec, &table, &stream, declarations.as_ref())?;
        // The 4:2:0 video space has no stored form, PS3.5 8.2, so the layout
        // is the route's own and the encoding is the encapsulated stream's.
        let layout = SampleLayout::new(
            3,
            PhotometricInterpretation::YbrPartial420,
            Some(PlanarConfiguration::Interleaved),
        )
        .map_err(|error| VideoRefusal::Colour(error_structure(&error)))?;
        // MPEG-2's colour is the stream's own, the shared rule, and the
        // range is always studio, H.262 having no range flag. A container
        // box that contradicts the stream is refused by name at open. The
        // plain build never reaches this: its open refused the codec above.
        #[cfg(feature = "mpeg2-worker")]
        let colour = if codec == VideoCodec::Mpeg2 {
            stream_colour(config.colour, config.container_colour)
                .map_err(VideoRefusal::Mpeg2)?
                .map(|description| VideoColour {
                    matrix_coefficients: description.matrix_coefficients,
                    full_range: description.full_range,
                })
        } else {
            config.colour.map(|description| VideoColour {
                matrix_coefficients: description.matrix_coefficients,
                full_range: description.full_range,
            })
        };
        #[cfg(not(feature = "mpeg2-worker"))]
        let transform = ColorTransform::resolve(
            layout,
            PixelDataEncoding::Encapsulated,
            DecodedPhotometric::Preserved,
            DecodedLayout::Preserved,
            None,
        )
        .map_err(|error| VideoRefusal::Colour(error_structure(&error)))?
        .with_video_colour(config.colour.map(|description| VideoColour {
            matrix_coefficients: description.matrix_coefficients,
            full_range: description.full_range,
        }))
        .map_err(|error| VideoRefusal::Colour(error_structure(&error)))?
        .with_sample_scale(display_scale(bits_stored))
        .map_err(|error| VideoRefusal::Colour(error_structure(&error)))?;
        // The mpeg2 build's own chain: the colour it computed above from the
        // stream, in place of the container box the plain build reads.
        #[cfg(feature = "mpeg2-worker")]
        let transform = ColorTransform::resolve(
            layout,
            PixelDataEncoding::Encapsulated,
            DecodedPhotometric::Preserved,
            DecodedLayout::Preserved,
            None,
        )
        .map_err(|error| VideoRefusal::Colour(error_structure(&error)))?
        .with_video_colour(colour)
        .map_err(|error| VideoRefusal::Colour(error_structure(&error)))?
        .with_sample_scale(display_scale(bits_stored))
        .map_err(|error| VideoRefusal::Colour(error_structure(&error)))?;
        // The presentation index and the picture facts of every decode
        // position, one pass.
        let samples = table.samples().len();
        let mut decode_to_presentation = vec![0_u32; samples];
        let mut heads = vec![0_u8; samples];
        for (presentation, sample) in table.samples().iter().enumerate() {
            if let Some(slot) = decode_to_presentation.get_mut(sample.decode_index) {
                *slot = u32::try_from(presentation).unwrap_or(u32::MAX);
            }
            let head = table
                .sample_data(&stream, sample)
                .map(|bytes| sample_head(bytes, codec, config.sample_format));
            let mut flags = if sample.starts_decode { HEAD_STARTS } else { 0 };
            if head.is_some_and(|head| head.rasl_leading) {
                flags |= HEAD_RASL;
            }
            if head.is_some_and(|head| head.cra) {
                flags |= HEAD_CRA;
            }
            if sample.no_output_of_prior_pics {
                flags |= HEAD_DISCARDS_PRIOR;
            }
            if sample.no_rasl_output && head.is_some_and(|head| head.cra) {
                flags |= HEAD_EOS_CRA;
            }
            if let Some(slot) = heads.get_mut(sample.decode_index) {
                *slot = flags;
            }
        }
        // The Rust session holds its own copy of the stream, its open's
        // one allocation, so the source drops its own once the session
        // holds one. A Rust producer's samples are never fed to WebCodecs
        // and its shows never plan, so nothing else reads the copy.
        #[cfg(feature = "mpeg2-worker")]
        let stream = if mpeg2.is_some() { Vec::new() } else { stream };
        // The starting depth is the table's own measured reorder depth,
        // exact for this stream, raised to a signalled VUI or SPS bound
        // only when one is present, R11. E.2.1's inference is no starting
        // value: an unsignalled stream carries no bound at all.
        let signalled = config
            .reorder_frames
            .and_then(|frames| usize::try_from(frames).ok())
            .unwrap_or(0);
        let reorder_depth = table_reorder_depth(&decode_to_presentation).max(signalled);
        // The instance's own declarations, beside the Bits Allocated its
        // transfer syntax declares, PS3.5 8.2.8 for H.264 and 8.2.11 for
        // HEVC Main 10. This is the diagnostic's expected value, read from
        // the syntax the parsed object carried, and never a decoded depth.
        let instance = declarations.map(|declared| InstanceDeclarations {
            declared,
            bits_allocated: if uid == HEVC_MAIN_10 { 16 } else { 8 },
        });
        Ok(Self {
            stream,
            table,
            codec,
            decode_to_presentation,
            heads,
            reorder_depth,
            state: None,
            transform,
            bits_stored,
            instance,
            #[cfg(feature = "mpeg2-worker")]
            mpeg2,
            #[cfg(feature = "mpeg2-worker")]
            mpeg2_frame: Frame {
                width: 0,
                height: 0,
                y: Vec::new(),
                cb: Vec::new(),
                cr: Vec::new(),
            },
        })
    }

    /// The mpeg2 build's side of the seam. It opens the Rust MPEG-2
    /// session of an MPEG-2 source, `None` for H.264 and HEVC.
    #[cfg(feature = "mpeg2-worker")]
    fn open_mpeg2(
        codec: VideoCodec,
        table: &SampleTable,
        stream: &[u8],
        declarations: Option<&VideoInstanceDeclarations>,
    ) -> Result<Option<Box<Mpeg2Session>>, VideoRefusal> {
        if codec != VideoCodec::Mpeg2 {
            return Ok(None);
        }
        // An odd visible size is refused here for a colour source, when the
        // source opens, the folder viewer's own ruling: 4:2:0's halving
        // needs whole chroma samples, so every show of such a source would
        // refuse anyway and the refusal belongs at open, named once. A
        // MONOCHROME2 source is exempt, the lead's S4 ruling: its frame is
        // the decoded Y plane alone, which the luma crop copies at any
        // size, odd included, so no conversion runs for it and the 4:2:0
        // sentence would be false.
        let mono = declarations.is_some_and(|declared| declared.samples_per_pixel == 1);
        if !mono {
            let config = table.codec_config();
            if !config.visible_size.width.is_multiple_of(2)
                || !config.visible_size.height.is_multiple_of(2)
            {
                return Err(VideoRefusal::Mpeg2(
                    "odd visible width or height, which the 4:2:0 conversion cannot halve",
                ));
            }
        }
        let session = Mpeg2Session::open(table, stream)
            .map_err(|error| VideoRefusal::Mpeg2(error.structure_name()))?;
        Ok(Some(Box::new(session)))
    }

    /// The demuxed table.
    #[must_use]
    pub fn table(&self) -> &SampleTable {
        &self.table
    }

    /// The bytes of one sample, from the container the demuxer read.
    #[must_use]
    pub fn sample_bytes(&self, presentation: usize) -> Option<&[u8]> {
        let sample = self.table.samples().get(presentation)?;
        self.table.sample_data(&self.stream, sample)
    }

    /// The chunk type of one sample. A sample the stream's own NAL types
    /// name a start point begins a decode, and every other sample continues
    /// one.
    #[must_use]
    pub fn chunk_type(&self, presentation: usize) -> Option<ChunkType> {
        let sample = self.table.samples().get(presentation)?;
        Some(if sample.starts_decode {
            ChunkType::Key
        } else {
            ChunkType::Delta
        })
    }

    /// The decoder configuration the source's table carries, for
    /// [`queue`]'s reconfigure after a reset. `None` has no WebCodecs
    /// registration, and the plain video build refuses MPEG-2 while the
    /// mpeg2 build's Rust session never queues.
    #[must_use]
    pub fn decoder_config(&self) -> Option<DecoderConfig<'_>> {
        let config = self.table.codec_config();
        Some(DecoderConfig {
            codec_string: config.codec_string.as_deref()?,
            description: config.description.as_deref(),
        })
    }

    /// Decode presentation sample `index` with the Rust MPEG-2 session into
    /// the visible I420 crop in `out`, F-242's slice A. The glue's
    /// synchronous `show` branch calls it, 1b step 4, and nothing else
    /// does. The function only exists under `mpeg2-worker`, so the plain
    /// video build never names it.
    ///
    /// # Errors
    ///
    /// [`VideoRefusal::Mpeg2`] naming the refused structure when the source
    /// is not MPEG-2, or the session or the crop refuses the sample.
    #[cfg(feature = "mpeg2-worker")]
    pub(crate) fn decode_rust(
        &mut self,
        index: usize,
        out: &mut Vec<u8>,
    ) -> Result<(), VideoRefusal> {
        let config = self.table.codec_config();
        let width = config.visible_size.width;
        let height = config.visible_size.height;
        let Some(session) = self.mpeg2.as_mut() else {
            return Err(VideoRefusal::Mpeg2(
                "an MPEG-2 decode without an MPEG-2 session",
            ));
        };
        session
            .decode_to(index, &mut self.mpeg2_frame)
            .map_err(|error| VideoRefusal::Mpeg2(error.structure_name()))?;
        // Slice D: a MONOCHROME2 source's crop is its Y plane alone, which
        // `visible_luma` copies at any visible size, odd included, so no
        // 4:2:0 conversion runs for it and none is refused, the lead's S4
        // ruling. Every other source takes the converted I420 crop.
        if self.monochrome2() {
            return visible_luma(&self.mpeg2_frame, width, height, out)
                .map_err(|error| VideoRefusal::Mpeg2(error.structure_name()));
        }
        visible_i420(&self.mpeg2_frame, width, height, out)
            .map_err(|error| VideoRefusal::Mpeg2(error.structure_name()))
    }

    /// Whether the frames come from the Rust session, 1b step 2: an MPEG-2
    /// source's session is the producer, and no WebCodecs decoder exists
    /// for it. The glue's install is its only caller, and the wasm32
    /// target alone compiles the glue, so the host check names this dead.
    #[cfg(feature = "mpeg2-worker")]
    #[allow(dead_code)]
    #[must_use]
    pub(crate) fn is_rust_producer(&self) -> bool {
        self.mpeg2.is_some()
    }

    /// Whether this source is a MONOCHROME2 video, slice D: an MPEG-2
    /// source whose instance declarations carry one sample per pixel, the
    /// single-component form PS3.5 8.2.5 and 8.2.6 admit for the MPEG-2
    /// syntaxes alone. A raw open carries no declarations and stays
    /// YBR_PARTIAL_420, the raw entry's own recorded limit, and so does
    /// every H.264 and HEVC instance, PS3.5 8.2.7.
    #[cfg(feature = "mpeg2-worker")]
    #[must_use]
    pub(crate) fn monochrome2(&self) -> bool {
        self.codec == VideoCodec::Mpeg2
            && self
                .instance
                .as_ref()
                .is_some_and(|instance| instance.declared.samples_per_pixel == 1)
    }

    /// Plan the queue work that shows presentation frame `target`.
    ///
    /// The span opens at the target's random access point, because a video
    /// frame depends on earlier frames of its group of pictures and no frame
    /// decodes alone. A start point is the stream's own IDR or IRAP rule and
    /// never the container's `stss` alone, so a frame in an open H.264 group
    /// decodes from the previous IDR. A RASL leading picture of a CRA is
    /// planned from the random access point before that CRA, because a
    /// decode that starts at the CRA drops it, H.265 8.1.3, and is refused
    /// by name when no earlier one exists or its own is a BLA, D2.
    ///
    /// The span closes at the first decode position after which a decoder
    /// that reorders by the stream's own depth has emitted the target, D3.
    /// The model is the reorder count of HEVC C.5.2.2 with the depth the
    /// source carries: each queued picture waits, and the earliest in
    /// presentation order is emitted while more than the depth wait, which
    /// is C.5.2.3's additional bumping on a DPB holding more than the
    /// depth. An H.264 or an HEVC IDR, or a BLA, past the start emits
    /// everything waiting first, C.4.4 with `no_output_of_prior_pics_flag`
    /// 0 and C.5.2.2 with `NoOutputOfPriorPicsFlag` 0. H.264's own
    /// C.4.5.3 bumps on DPB fullness and on an IDR or mmco 5 and reads no
    /// `max_num_reorder_frames`, so it is not the counting rule modelled
    /// here. Sequential frames inside a group therefore queue one chunk
    /// each. A target the model emits only at the end of the table is
    /// planned with a flush.
    ///
    /// A reset plan is refused when the start point carries no in-band
    /// parameter sets and the source's description carries no sequence
    /// parameter set for the decoder to configure from: a transport
    /// stream or an Annex B byte stream has no record, an avc3 entry with
    /// `numOfSequenceParameterSets` 0 and an hev1 entry without an SPS
    /// array carry none, R20.
    ///
    /// # Errors
    ///
    /// [`VideoRefusal::OutOfRange`], [`VideoRefusal::NoRandomAccess`],
    /// [`VideoRefusal::NoStartBeforeRasl`] and
    /// [`VideoRefusal::NoParameterSets`].
    pub fn plan(&self, target: usize) -> Result<Plan, VideoRefusal> {
        let Some(sample) = self.table.samples().get(target) else {
            return Err(VideoRefusal::OutOfRange);
        };
        let random_access = self.random_access_for(sample.decode_index)?;
        let reset = match self.state {
            // The target's frame was never emitted, and either the
            // decoder's state still descends from the target's random
            // access point or every chunk the target descends from is
            // already handed to it from the feed's own start, so the
            // decode continues on what the decoder holds. Everything fed
            // stays, S1. The second arm keeps the over-queued tail of a
            // deeper model from turning the shows that follow into group
            // re-decodes, R11, and its random access guard keeps a target
            // whose group was never fed, because the feed began after a
            // later start, from continuing on a decoder that holds none of
            // its chunks, R15.
            Some(state)
                if state.last_output.is_none_or(|emitted| target > emitted)
                    && (state.random_access == random_access
                        || (sample.decode_index <= state.fed_through
                            && random_access >= state.started_at)) =>
            {
                false
            }
            // The target's frame was already emitted and closed, or the
            // decoder consumed a start point outside the target's group
            // with the target's own chunks unfed, so the span is queued
            // again from the target's own random access point.
            _ => true,
        };
        if reset && !self.table.codec_config().description_has_sps {
            // A decoder whose description carries no sequence parameter
            // set, or that has none, needs the parameter sets in the
            // sample the span starts at, so a seek to one without them is
            // refused by name, R20.
            let carries = self
                .presentation_of_decode_index(random_access)
                .and_then(|start| self.sample_bytes(start))
                .is_some_and(|bytes| {
                    sample_head(bytes, self.codec, self.table.codec_config().sample_format)
                        .parameter_sets
                });
            if !carries {
                return Err(VideoRefusal::NoParameterSets);
            }
        }
        let (through, flush) = self.emitted_through(random_access, target);
        let from = match self.state {
            Some(state) if !reset => state.fed_through.saturating_add(1),
            _ => random_access,
        };
        Ok(Plan {
            random_access,
            from_decode_index: from,
            through_decode_index: through,
            reset,
            flush,
        })
    }

    /// The random access point a decode of the frame at `decode_index`
    /// starts from, with D2's RASL rule.
    fn random_access_for(&self, decode_index: usize) -> Result<usize, VideoRefusal> {
        random_access_in(&self.heads, decode_index)
    }

    /// The picture facts of one decode position, zero outside the table.
    fn head(&self, decode_index: usize) -> u8 {
        self.heads.get(decode_index).copied().unwrap_or(0)
    }

    /// The bumping model of [`Self::plan`]: queue decode positions from
    /// `random_access` and return the first after which the target has been
    /// emitted, with `true` when only the end-of-table flush emits it.
    fn emitted_through(&self, random_access: usize, target: usize) -> (usize, bool) {
        // The pictures waiting in the model, by presentation index. The
        // depth is small, so a sorted vector is the whole structure.
        //
        // The start's own RASL pictures are decoded and never output, H.265
        // 8.1.3, and the model lets them wait all the same. That changes no
        // other picture's emission: a RASL picture precedes every RADL and
        // trailing picture of its CRA in output order, 7.4.2.2, so it is
        // always the earliest waiting, and the loop below emits every
        // waiting RASL picture before any other one leaves.
        let mut waiting: Vec<usize> = Vec::new();
        let last = self.decode_to_presentation.len().saturating_sub(1);
        for position in random_access..=last {
            let head = self.head(position);
            // A start point past the span's own: a picture that discards
            // the waiting when decoded mid-sequence, the H.264 C.4.4 flag 1
            // IDR, the HEVC IDR or BLA whose slice header carries the flag
            // 1, 7.3.6.1, and the CRA whose NoRaslOutputFlag 1 C.5.2.2
            // makes the discard, so the span ends before it and the flush
            // outputs the waiting first, R11. The walk only reaches such a
            // start past the target's own decode position, so the target
            // is among the waiting: the random access point is the nearest
            // start at or before it, the one start between is a RASL
            // target's own CRA, which no rule marks, D1, and every marked
            // kind drops its own RASL pictures, so none is a target.
            // Otherwise an IDR or a BLA emits everything waiting before it
            // is decoded, C.4.4 and C.5.2.2. A CRA without the discard
            // keeps the decode running.
            if position > random_access && head & HEAD_STARTS != 0 {
                if head & HEAD_DISCARDS_PRIOR != 0 {
                    return (position - 1, true);
                }
                if head & HEAD_CRA == 0 {
                    if waiting.contains(&target) {
                        return (position, false);
                    }
                    waiting.clear();
                }
            }
            if let Some(presentation) = self.presentation_of_decode_index(position) {
                let at = waiting.partition_point(|&waits| waits < presentation);
                waiting.insert(at, presentation);
            }
            while waiting.len() > self.reorder_depth {
                if waiting.remove(0) == target {
                    return (position, false);
                }
            }
        }
        (last, true)
    }

    /// Record that a plan's span is queued.
    ///
    /// A reset re-founds the state on the plan's random access point with
    /// nothing emitted yet. A continuation keeps the output position the
    /// state has reached and moves only what was handed to the decoder. In
    /// both branches the state's random access point follows the last start
    /// point of everything the decoder consumed, so a plan whose target's
    /// group start was already handed to the decoder continues instead of
    /// re-queueing the group, S1.
    pub fn note_fed(&mut self, plan: Plan) {
        let mut next = match self.state {
            Some(state) if !plan.reset => FeedState {
                fed_through: state.fed_through.max(plan.through_decode_index),
                ..state
            },
            _ => FeedState {
                random_access: plan.random_access,
                started_at: plan.random_access,
                fed_through: plan.through_decode_index,
                last_output: None,
            },
        };
        if let Some(consumed) = self.last_start_at_or_before(next.fed_through) {
            next.random_access = consumed;
        }
        self.state = Some(next);
    }

    /// The last decode position at or before `decode_index` whose picture
    /// starts a decode, or `None` when none does. The decoder consumed
    /// every position of a queued span, so this is the random access point
    /// its own state descends from.
    fn last_start_at_or_before(&self, decode_index: usize) -> Option<usize> {
        (0..=decode_index)
            .rev()
            .find(|&position| self.head(position) & HEAD_STARTS != 0)
    }

    /// Record that the decoder emitted the frame of one presentation index.
    /// Only the output callback calls this, D3.
    pub fn note_output(&mut self, presentation: usize) {
        if let Some(state) = &mut self.state {
            state.last_output = Some(
                state
                    .last_output
                    .map_or(presentation, |emitted| emitted.max(presentation)),
            );
        }
    }

    /// Drop the feed state, so the next plan queues from its own random
    /// access point. The decoder's flush path uses this, because a flush
    /// makes the decoder demand a key chunk next.
    pub fn reset_feed(&mut self) {
        self.state = None;
    }

    /// Raise the model's reorder depth by one, after a backstop flush that
    /// emitted its target, Q2 and R11. A decoder whose output window
    /// exceeds the stream's own bound stalls every show until the model
    /// waits deeper, so each backstop flush of a drained queue that
    /// produced the target raises the depth and later plans queue further
    /// before they end in a flush. A flush that produced nothing raises
    /// nothing, because that stall had another cause, and neither does a
    /// flush whose queue never drained, R17. The depth never passes
    /// [`MAX_DPB_FRAMES`].
    pub fn raise_reorder_depth(&mut self) {
        self.reorder_depth = self.reorder_depth.saturating_add(1).min(MAX_DPB_FRAMES);
    }

    /// The post-flush step of one flush, in one place for the glue and the
    /// native driver, R14. At issue the feed state drops, before the
    /// await, R12, so a show arriving during the flush plans a reset. At
    /// settle the model's depth raises only when the queue had drained
    /// when the flush was issued and the verdict carries the target, R11
    /// and R17: a flush of a queue that never drained had another cause,
    /// and says nothing about the decoder's output window.
    pub fn flush_step(&mut self, moment: FlushMoment) {
        match moment {
            FlushMoment::Issued => self.reset_feed(),
            FlushMoment::Settled { drained, verdict } => {
                if drained
                    && matches!(
                        verdict,
                        FlushVerdict::AwaitCopy | FlushVerdict::Settled(Ok(()))
                    )
                {
                    self.raise_reorder_depth();
                }
            }
        }
    }

    /// The duration of one frame of the stream in milliseconds, from the
    /// table's own presentation times: the delta between the target and its
    /// predecessor in presentation order, or its successor when the target
    /// is the first, over the container's timescale. The backstop's bounded
    /// wait is twice this duration once the duration clears the backstop
    /// floor, Q2. `None` when the container carries no timescale, which a
    /// bare elementary stream does not, so the backstop's bounds floor
    /// there.
    #[must_use]
    pub fn frame_duration_ms(&self, target: usize) -> Option<u64> {
        let samples = self.table.samples();
        let timescale = u64::from(self.table.timescale()?.get());
        let (before, after) = if target == 0 {
            (0, 1)
        } else {
            (target - 1, target)
        };
        let delta = samples
            .get(after)?
            .pts
            .checked_sub(samples.get(before)?.pts)?;
        let millis = delta
            .checked_mul(1_000)?
            .checked_div(i64::try_from(timescale).ok()?)?;
        Some(u64::try_from(millis).unwrap_or(1).max(1))
    }

    /// The backstop's bound and ceiling for one target, in milliseconds,
    /// R10 and R13. The bound is two frame durations of the stream, floored
    /// at twice [`BACKSTOP_FLOOR_MS`] when the container carries no
    /// timescale or one under the floor, so no bound is under twice the
    /// floor. The ceiling is the bound times
    /// [`BACKSTOP_CEILING_MULTIPLE`], counted since the span was queued,
    /// so no show waits forever.
    #[must_use]
    pub fn backstop_bounds(&self, target: usize) -> (u64, u64) {
        let bound = self
            .frame_duration_ms(target)
            .map_or(BACKSTOP_FLOOR_MS, |ms| ms.max(BACKSTOP_FLOOR_MS))
            .saturating_mul(2);
        (bound, bound.saturating_mul(BACKSTOP_CEILING_MULTIPLE))
    }

    /// The presentation index of one decode position.
    #[must_use]
    pub fn presentation_of_decode_index(&self, decode_index: usize) -> Option<usize> {
        self.decode_to_presentation
            .get(decode_index)
            .and_then(|&presentation| usize::try_from(presentation).ok())
    }

    /// The byte ranges of the tight packed copy of one frame's visible
    /// rectangle, in the order the WebCodecs copy writes them.
    ///
    /// The WebCodecs "Compute Layout and Allocation Size" algorithm, read on
    /// 2026-11-12, notes that a copy without an explicit layout defaults to
    /// tight packing, so each plane is `sourceWidthBytes` wide with no
    /// padding and the planes follow one another in order. The visible
    /// rectangle of a 4:2:0 frame is even on both axes, which the
    /// conversion requires and refuses otherwise.
    ///
    /// Returns `(luma, chroma one, chroma two)` ranges for the separate
    /// plane formats and `(luma, chroma pairs)` for `NV12`.
    ///
    /// # Errors
    ///
    /// [`VideoRefusal::Format`] when the layout does not fit `copy`.
    ///
    /// S48 composition repair R3. Only the unit tests below call this, so it
    /// is compiled for them alone, and the shipped video module, which
    /// reads the layout through `video_plane_layout`, carries no dead copy.
    #[cfg(test)]
    pub fn slice_copy(
        &self,
        copy: &[u8],
        format: PlaneFormat,
        columns: usize,
        rows: usize,
    ) -> Result<([RangeUsz; 2], Option<RangeUsz>), VideoRefusal> {
        let layout = video_plane_layout(format, columns, rows).map_err(|_| VideoRefusal::Format)?;
        if layout.required_bytes() > copy.len() {
            return Err(VideoRefusal::Format);
        }
        Ok(([layout.luma, layout.chroma], layout.cr))
    }

    /// Convert one frame's planes into interleaved `f32` RGB samples, the
    /// form a session commits, with the display scale the data set's Bits
    /// Stored chose and the matrix and range the stream signalled.
    ///
    /// # Errors
    ///
    /// [`VideoRefusal::BitsStored`] when Bits Stored disagrees with the
    /// planes' depth, and [`VideoRefusal::Colour`] for a conversion refusal.
    pub fn convert(
        &self,
        planes: &VideoPlanes<'_>,
        columns: usize,
        destination: &mut [Rgb],
    ) -> Result<(), VideoRefusal> {
        let depth = match planes {
            VideoPlanes::I420 { .. } | VideoPlanes::Nv12 { .. } => 8,
            VideoPlanes::I420P10 { .. } => 10,
        };
        if u16::from(self.transform.sample_scale().shift()) + 8 != depth {
            return Err(VideoRefusal::BitsStored {
                bits_stored: self.bits_stored,
                depth,
            });
        }
        self.transform
            .map_video_planes(planes, columns, destination)
            .map_err(|error| VideoRefusal::Colour(error_structure(&error)))
    }

    /// The metadata the shell and an inspector read, as UTF-8 JSON.
    ///
    /// Every string field is a name this demuxer or the standards chose, so
    /// no JSON quoting of caller text is needed.
    #[must_use]
    pub fn metadata_json(&self) -> Vec<u8> {
        let config = self.table.codec_config();
        let mut out = Vec::new();
        out.extend_from_slice(b"{\"samples\":");
        push_number(&mut out, samples_as_u64(self.table.samples().len()));
        out.extend_from_slice(b",\"container\":");
        push_string(&mut out, container_name(self.table.container()));
        out.extend_from_slice(b",\"codec\":");
        match &config.codec_string {
            Some(codec) => push_string(&mut out, codec),
            None => out.extend_from_slice(b"null"),
        }
        out.extend_from_slice(b",\"codedWidth\":");
        push_number(&mut out, u64::from(config.coded_size.width));
        out.extend_from_slice(b",\"codedHeight\":");
        push_number(&mut out, u64::from(config.coded_size.height));
        out.extend_from_slice(b",\"visibleWidth\":");
        push_number(&mut out, u64::from(config.visible_size.width));
        out.extend_from_slice(b",\"visibleHeight\":");
        push_number(&mut out, u64::from(config.visible_size.height));
        out.extend_from_slice(b",\"audio\":");
        out.extend_from_slice(if config.has_audio { b"true" } else { b"false" });
        out.extend_from_slice(b",\"interlaced\":");
        out.extend_from_slice(if config.interlaced { b"true" } else { b"false" });
        out.extend_from_slice(b",\"timescale\":");
        match self.table.timescale() {
            Some(timescale) => push_number(&mut out, u64::from(timescale.get())),
            None => out.extend_from_slice(b"null"),
        }
        out.extend_from_slice(b",\"pts\":[");
        for (index, sample) in self.table.samples().iter().enumerate() {
            if index > 0 {
                out.push(b',');
            }
            push_i64(&mut out, sample.pts);
        }
        out.push(b']');
        out.extend_from_slice(b",\"colour\":");
        match config.colour {
            Some(colour) => {
                out.extend_from_slice(b"{\"matrix_coefficients\":");
                push_number(&mut out, u64::from(colour.matrix_coefficients));
                out.extend_from_slice(b",\"full_range\":");
                out.extend_from_slice(if colour.full_range { b"true" } else { b"false" });
                out.extend_from_slice(b",\"code_point_source\":");
                push_string(&mut out, colour_source_name(colour.code_point_source));
                out.extend_from_slice(b",\"range_source\":");
                push_string(&mut out, colour_source_name(colour.range_source));
                out.push(b'}');
            }
            None => out.extend_from_slice(b"null"),
        }
        // Slice D, mpeg2 build only: the photometric the route draws. An
        // MPEG-2 source whose instance declares one sample per pixel is
        // MONOCHROME2, PS3.5 8.2.5 and 8.2.6, and every other video open,
        // including a raw open whose auxiliaries carry no declarations,
        // stays YBR_PARTIAL_420. The plain build's JSON stays byte for
        // byte the one HEAD's video module wrote.
        #[cfg(feature = "mpeg2-worker")]
        {
            out.extend_from_slice(b",\"photometric\":");
            push_string(
                &mut out,
                if self.monochrome2() {
                    "MONOCHROME2"
                } else {
                    "YBR_PARTIAL_420"
                },
            );
        }
        // The instance's own disagreement records, PS3.5 8.2.7 to 8.2.11.
        // The field is absent on a raw open and on an instance whose
        // declarations agree with the stream and the syntax, and a present
        // record is a diagnostic the stream stays authoritative over.
        if let Some(instance) = &self.instance {
            let records = disagreement_records(
                &instance.declared,
                instance.bits_allocated,
                config,
                self.table.samples().len(),
            );
            if !records.is_empty() {
                out.extend_from_slice(b",\"disagreements\":[");
                for (index, disagreement) in records.iter().enumerate() {
                    if index > 0 {
                        out.push(b',');
                    }
                    out.extend_from_slice(b"{\"field\":");
                    push_string(&mut out, disagreement.field);
                    out.extend_from_slice(b",\"declared\":");
                    push_number(&mut out, disagreement.declared);
                    out.extend_from_slice(b",\"expected\":");
                    push_number(&mut out, disagreement.expected);
                    out.extend_from_slice(b",\"basis\":");
                    push_string(&mut out, disagreement.basis);
                    out.push(b'}');
                }
                out.push(b']');
            }
        }
        out.push(b'}');
        out
    }
}

/// One chunk the source hands the decoder, before any browser type exists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Chunk<'a> {
    /// The sample's bytes.
    pub bytes: &'a [u8],
    /// Whether the chunk starts a decode.
    pub kind: ChunkType,
    /// The presentation index the decoder stamps as the chunk's timestamp,
    /// times a million microseconds when it does. The index is bounded by
    /// the table's 2^21 samples, so the stamp is at most 2^21 times a
    /// million, exact in f64, D3's unit.
    pub index: u32,
}

/// The decoder configuration a source's table carries, borrowed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DecoderConfig<'a> {
    /// The WebCodecs codec string.
    pub codec_string: &'a str,
    /// The `avcC` or `hvcC` description record, present for MP4 only.
    pub description: Option<&'a [u8]>,
}

/// The decoder side of the queue, so the queue's own decisions run against
/// a decoder honouring the WebCodecs state machine in a test. The glue
/// implements it over the browser's `VideoDecoder`.
pub trait DecodeTarget {
    /// Configure the decoder from the source's own configuration.
    ///
    /// # Errors
    ///
    /// Whatever the decoder refuses, named.
    fn configure(&mut self, config: &DecoderConfig<'_>) -> Result<(), VideoRefusal>;

    /// Reset the decoder. The WebCodecs reset algorithm puts the decoder in
    /// the unconfigured state, so [`queue`] configures after every reset.
    ///
    /// # Errors
    ///
    /// Whatever the decoder refuses, named.
    fn reset(&mut self) -> Result<(), VideoRefusal>;

    /// Queue one chunk.
    ///
    /// # Errors
    ///
    /// Whatever the decoder refuses, named.
    fn decode(&mut self, chunk: &Chunk<'_>) -> Result<(), VideoRefusal>;
}

/// Queue one plan's chunks in decode order, each stamped with its
/// presentation index in microseconds.
///
/// A reset is followed by a configure, because the WebCodecs reset
/// algorithm leaves the decoder unconfigured and decode refuses until
/// configure returns. A continuation whose target's chunks are all queued
/// already has an empty span and queues nothing, because only the target's
/// output is owed.
///
/// # Errors
///
/// [`VideoRefusal::OutOfRange`] for a plan outside the table and the
/// decoder's own refusals, named.
pub fn queue<D: DecodeTarget>(
    source: &VideoSource,
    decoder: &mut D,
    plan: Plan,
) -> Result<(), VideoRefusal> {
    if plan.reset {
        // A WebCodecs reconfigure never runs for a Rust producer, 1b step
        // 4, so the plain build's refusal keeps its own shape and the
        // mpeg2 build's names the invariant.
        #[cfg(not(feature = "mpeg2-worker"))]
        let config = source.decoder_config().ok_or(VideoRefusal::Mpeg2)?;
        #[cfg(feature = "mpeg2-worker")]
        let config = source.decoder_config().ok_or(VideoRefusal::Mpeg2(
            "a WebCodecs queue for a Rust-decoded stream",
        ))?;
        decoder.reset()?;
        decoder.configure(&config)?;
    }
    for decode_index in plan.span() {
        let presentation = source
            .presentation_of_decode_index(decode_index)
            .ok_or(VideoRefusal::OutOfRange)?;
        let kind = source
            .chunk_type(presentation)
            .ok_or(VideoRefusal::OutOfRange)?;
        let bytes = source
            .sample_bytes(presentation)
            .ok_or(VideoRefusal::OutOfRange)?;
        let index = u32::try_from(presentation).map_err(|_| VideoRefusal::OutOfRange)?;
        decoder.decode(&Chunk { bytes, kind, index })?;
    }
    Ok(())
}

/// The decoder's history is a held frame only while the current session
/// still owns its committed samples for this accepted source and selection.
#[cfg(any(target_arch = "wasm32", test))]
fn held_frame_committed(
    session: &crate::session::Session,
    shown: Option<usize>,
    index: usize,
    epoch: u32,
) -> bool {
    let Ok(selected) = u32::try_from(index) else {
        return false;
    };
    shown == Some(index) && session.has_committed_video_frame(selected, epoch)
}

/// Whether a request for the already shown sample answers the held frame
/// with no show of its own. It does only when no show is outstanding, D1:
/// a conflicting pending choice retires even when the new target is
/// already visible, so the glue falls through to its retire-and-answer
/// arm instead. `shown` says the sample is the committed one and
/// `outstanding` that any show still waits.
#[must_use]
pub fn held_frame_answers(shown: bool, outstanding: bool) -> bool {
    shown && !outstanding
}

/// What the output callback does with one emitted frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputAction {
    /// The frame is the current show's target, so its planes are copied
    /// under that show's generation.
    Copy {
        /// The show's generation, which its commit is checked against.
        generation: u64,
    },
    /// The frame belongs to no show waiting for it, so it is closed at once.
    Close,
}

/// Decide what to do with the frame the decoder emitted for `presentation`,
/// given the current show's target and generation. The source records the
/// output first, because the feed state follows outputs only, D3.
pub fn on_output(
    source: &mut VideoSource,
    presentation: usize,
    target: Option<usize>,
    generation: u64,
) -> OutputAction {
    source.note_output(presentation);
    if target == Some(presentation) {
        OutputAction::Copy { generation }
    } else {
        OutputAction::Close
    }
}

/// What a flush-path show does once its flush has settled, D3.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FlushVerdict {
    /// The show already has its outcome.
    Settled(Result<(), VideoRefusal>),
    /// The target's frame was emitted and its copy has not settled, so the
    /// show waits for the copy rather than deciding without it.
    AwaitCopy,
}

/// One moment of a flush's life, [`VideoSource::flush_step`]'s input, R14.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FlushMoment {
    /// The flush was just issued, before its await: the feed state drops
    /// now, R12, so a show arriving during the flush plans a reset.
    Issued,
    /// The flush settled with this verdict, and with whether the decoder's
    /// queue had drained when the flush was issued, R17.
    Settled {
        drained: bool,
        verdict: FlushVerdict,
    },
}

/// The shows one session has outstanding, each with its own outcome keyed
/// by its source epoch and generation, so a superseded show settles with
/// its own refusal instead of dropping its promise, D4. A show generation
/// is meaningful only within its own source epoch, D2: the replacement's
/// same numeric generation is a different record, and an old copy can
/// neither commit into it nor settle its wait.
///
/// `W` is the wake handle the glue stores beside each record and is opaque
/// here: the glue stores a JavaScript resolver, a test a sentinel.
#[derive(Debug, Default)]
pub struct Waits<W> {
    records: Vec<Record<W>>,
}

#[derive(Debug)]
struct Record<W> {
    /// The source epoch the show belongs to, D2.
    epoch: u32,
    generation: u64,
    settled: Option<W>,
    /// Whether the target's frame was emitted and its copy started.
    received: bool,
    outcome: Option<Result<(), VideoRefusal>>,
}

impl<W: Clone> Waits<W> {
    /// Open the wait of one show. Every show still outstanding is settled
    /// with [`VideoRefusal::Superseded`] and its handles returned, so the
    /// glue can wake them once its own borrow is done.
    pub fn begin(&mut self, epoch: u32, generation: u64) -> Vec<W> {
        let woken = self.refuse_all(VideoRefusal::Superseded);
        self.records.push(Record {
            epoch,
            generation,
            settled: None,
            received: false,
            outcome: None,
        });
        woken
    }

    /// Arm one show's resolver for its wait.
    pub fn arm(&mut self, epoch: u32, generation: u64, settled: W) {
        if let Some(record) = self.record(epoch, generation) {
            record.settled = Some(settled);
        }
    }

    /// Record that the show's target frame was emitted and its copy began.
    pub fn receive(&mut self, epoch: u32, generation: u64) {
        if let Some(record) = self.record(epoch, generation) {
            record.received = true;
        }
    }

    /// Whether a settled copy may still commit for this show: the show is
    /// outstanding and nothing has refused it, D3. A superseded, released
    /// or refused show never commits its frame later, and a show of a
    /// replaced source never commits into the replacement, D2.
    #[must_use]
    pub fn may_commit(&self, epoch: u32, generation: u64) -> bool {
        self.records.iter().any(|record| {
            record.epoch == epoch && record.generation == generation && record.outcome.is_none()
        })
    }

    /// Whether the show's target frame was emitted and its copy began. The
    /// backstop reads it so a copy in flight is never flushed over, Q2.
    #[must_use]
    pub fn received(&self, epoch: u32, generation: u64) -> bool {
        self.records.iter().any(|record| {
            record.epoch == epoch && record.generation == generation && record.received
        })
    }

    /// The decision of a flush-path show once its flush has settled: its
    /// own outcome when it has one, the copy's when the target was emitted,
    /// and otherwise [`VideoRefusal::NoOutput`], settled here so a late copy
    /// cannot commit for it. Observing a settled result preserves it for the
    /// owning show's consuming [`Self::take`] call.
    pub fn after_flush(&mut self, epoch: u32, generation: u64) -> FlushVerdict {
        let Some(record) = self.record(epoch, generation) else {
            return FlushVerdict::Settled(Err(VideoRefusal::Superseded));
        };
        if let Some(outcome) = record.outcome.clone() {
            return FlushVerdict::Settled(outcome);
        }
        if record.received {
            return FlushVerdict::AwaitCopy;
        }
        record.outcome = Some(Err(VideoRefusal::NoOutput));
        FlushVerdict::Settled(Err(VideoRefusal::NoOutput))
    }

    /// Take one show's outcome, if some path has settled it.
    pub fn take(&mut self, epoch: u32, generation: u64) -> Option<Result<(), VideoRefusal>> {
        self.record(epoch, generation)?.outcome.take()
    }

    /// Settle one show with its own outcome and return its wake handle.
    pub fn settle(
        &mut self,
        epoch: u32,
        generation: u64,
        outcome: Result<(), VideoRefusal>,
    ) -> Vec<W> {
        let mut woken = Vec::new();
        if let Some(record) = self.record(epoch, generation)
            && record.outcome.is_none()
        {
            record.outcome = Some(outcome);
            if let Some(settled) = &record.settled {
                woken.push(settled.clone());
            }
        }
        woken
    }

    /// Settle every outstanding show with `refusal` and return the handles,
    /// so a decoder error or a release wakes them all.
    pub fn refuse_all(&mut self, refusal: VideoRefusal) -> Vec<W> {
        let mut woken = Vec::new();
        for record in &mut self.records {
            if record.outcome.is_none() {
                record.outcome = Some(Err(refusal.clone()));
                if let Some(settled) = &record.settled {
                    woken.push(settled.clone());
                }
            }
        }
        woken
    }

    /// Whether any show is still outstanding: armed and not yet settled.
    /// A settled record whose task has not yet removed it is not
    /// outstanding, because it may not commit and needs no retirement.
    #[must_use]
    pub fn has_outstanding(&self) -> bool {
        self.records.iter().any(|record| record.outcome.is_none())
    }

    /// Drop one show's record, which its own task does once it has taken
    /// its outcome.
    pub fn remove(&mut self, epoch: u32, generation: u64) {
        self.records
            .retain(|record| !(record.epoch == epoch && record.generation == generation));
    }

    fn record(&mut self, epoch: u32, generation: u64) -> Option<&mut Record<W>> {
        self.records
            .iter_mut()
            .find(|record| record.epoch == epoch && record.generation == generation)
    }
}

/// The geometry the browser reports for one decoded frame, in the units the
/// WebCodecs `VideoFrame` attributes carry.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameGeometry {
    /// `visibleRect.width` and `visibleRect.height`, absent when the frame
    /// has none.
    pub visible: Option<(f64, f64)>,
    /// `displayWidth` and `displayHeight`, which an anamorphic stream scales
    /// by its sample aspect.
    pub display: (u32, u32),
}

/// The columns and rows of the copy, D2 and S4: the visible rectangle the
/// copy writes, never the display size, which a 720 by 480 stream with SAR
/// 8:9 reports as 640 by 480 while its copy holds 720 columns.
///
/// # Errors
///
/// [`VideoRefusal::Format`] for a frame with no visible rectangle or a
/// dimension that is negative, fractional or past a `u32`.
pub fn copy_extent(geometry: FrameGeometry) -> Result<(usize, usize), VideoRefusal> {
    let (width, height) = geometry.visible.ok_or(VideoRefusal::Format)?;
    Ok((visible_dimension(width)?, visible_dimension(height)?))
}

/// One dimension of the visible rectangle. The WebCodecs visible rectangle
/// is unsigned long, so a value that is negative, fractional or past a u32
/// is a refusal. The integer is found by search, the shape
/// [`presentation_of_timestamp_f64`] uses, so the float never narrows
/// through an `as`.
fn visible_dimension(raw: f64) -> Result<usize, VideoRefusal> {
    if !raw.is_finite() || raw < 0.0 || raw.fract() > 0.0 || raw > f64::from(u32::MAX) {
        return Err(VideoRefusal::Format);
    }
    // The largest u32 whose value is at most `raw`, which is `raw` itself.
    let mut low: u32 = 0;
    let mut high: u32 = u32::MAX;
    while low < high {
        let mid = low + (high - low) / 2 + 1;
        if f64::from(mid) <= raw {
            low = mid;
        } else {
            high = mid - 1;
        }
    }
    usize::try_from(low).map_err(|_| VideoRefusal::Format)
}

/// The reused buffers of one session's conversions, so a cine run keeps
/// one allocation of each across frames.
#[derive(Debug, Default)]
pub struct Buffers {
    /// The 10-bit form's samples, read from the copy's bytes.
    pub words: Vec<u16>,
    /// The converted `f32` RGB pixels.
    pub scratch: Vec<Rgb>,
    /// The Rust producer's decoded tight I420 crop, reused across frames
    /// as `scratch` already is, 1b step 5. Only the mpeg2 build's
    /// synchronous branch fills it, so the plain video build's buffer
    /// shape is the one it recorded.
    #[cfg(feature = "mpeg2-worker")]
    pub planes: Vec<u8>,
}

/// One frame's copy as the output callback read it, before it lands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Landing {
    /// The decoder's plane format.
    pub format: PlaneFormat,
    /// The visible rectangle's columns.
    pub columns: usize,
    /// The visible rectangle's rows.
    pub rows: usize,
    /// The tight copy's byte length, `allocationSize`.
    pub size: u32,
    /// The sample index the frame is committed under.
    pub target: usize,
    /// The stack epoch the source's open configured.
    pub epoch: u32,
}

/// Land one copied frame in the core and commit it, R7 and D1.
///
/// Everything here is synchronous, so the session's one bulk slot is held
/// only inside this call and never across an await. `fill` writes the
/// copy's bytes into the slot, which in the worker is js-sys's
/// `Uint8Array::copy_to` reading the transient buffer `copyTo` wrote, the
/// worker side of the channel whose shell side is
/// `packages/core/src/bulk.ts`. The slot is released on every path
/// once the planes are converted, then the converted frame takes the slot
/// and commits under the target's sample index.
///
/// The heap allocations one landed frame makes, counted from this path
/// rather than by an allocator probe, which would need `unsafe`: the copy's
/// slot and the commit's slot, each zero-filled by [`Session::alloc`] and
/// each freed before this call returns, the commit's after the session has
/// copied it into its own reused frame buffers. The pixel buffers in
/// [`Buffers`] are reused across frames and grow only for a larger frame.
/// The transient buffer `copyTo` writes is not the worker's only other
/// per-frame cost: each queued chunk builds a `Uint8Array` and an
/// `EncodedVideoChunk`, each output runs in its own `spawn_local` task, and
/// each show arms a `Promise` with an `Rc<RefCell>` resolver and a `Waits`
/// record, whose settle paths return result `Vec`s when a resolver is
/// armed. The backstop adds, per tick a show waits, one `Promise`, one
/// closure and one two element `Array` for the `setTimeout` tick it races
/// the show's resolver with, and nothing per show beyond the arm those
/// costs already sit beside. The commit's zero fill is channel 2's `alloc`
/// contract, which the render module shares, so it stays.
///
/// [`Session::alloc`]: crate::session::Session::alloc
///
/// # Errors
///
/// [`VideoRefusal::Busy`] when the slot is held, `fill`'s own refusal, the
/// conversion's refusals, and [`VideoRefusal::Commit`] for a refused
/// commit. The slot is free after every one of them.
pub fn land_frame(
    session: &mut crate::session::Session,
    source: &VideoSource,
    buffers: &mut Buffers,
    landing: Landing,
    fill: impl FnOnce(&mut [u8]) -> Result<(), VideoRefusal>,
) -> Result<(), VideoRefusal> {
    let address = session.alloc(landing.size);
    if address == 0 {
        return Err(VideoRefusal::Busy);
    }
    let ticket = session.bulk_ticket();
    let converted = match session.bulk_mut(address) {
        #[cfg(not(feature = "mpeg2-worker"))]
        Some(slot) => fill(slot).and_then(|()| {
            let planes = build_planes(
                &mut buffers.words,
                slot,
                source,
                landing.format,
                landing.columns,
                landing.rows,
            )?;
            let pixels = destination_len(&planes)?;
            buffers.scratch.clear();
            buffers.scratch.resize(pixels, Rgb::BLACK);
            source.convert(&planes, landing.columns, &mut buffers.scratch)
        }),
        // The mpeg2 build's shared tail, the one `land_planes` also takes.
        #[cfg(feature = "mpeg2-worker")]
        Some(slot) => fill(slot).and_then(|()| {
            let planes = build_planes(
                &mut buffers.words,
                slot,
                source,
                landing.format,
                landing.columns,
                landing.rows,
            )?;
            convert_tail(source, &mut buffers.scratch, &planes, &landing)
        }),
        None => Err(VideoRefusal::Commit),
    };
    // The copy's slot is free on every path from here, so a failed copy
    // never leaves the session without its one slot, D1.
    let _copy_released = session.release_bulk(ticket);
    converted?;
    commit_converted(session, &buffers.scratch, landing)
}

/// The convert tail [`land_frame`] and [`land_planes`] share, 1b step 6:
/// the converted pixel count, the scratch resize and the conversion, so
/// the conversion exists once. The caller owns the commit, because a
/// copied frame's slot must be released before it. Only the mpeg2 build
/// names it: the plain build's [`land_frame`] keeps the inline tail it
/// always had, so its compiled code is unchanged.
#[cfg(feature = "mpeg2-worker")]
fn convert_tail(
    source: &VideoSource,
    scratch: &mut Vec<Rgb>,
    planes: &VideoPlanes<'_>,
    landing: &Landing,
) -> Result<(), VideoRefusal> {
    let pixels = destination_len(planes)?;
    scratch.clear();
    scratch.resize(pixels, Rgb::BLACK);
    source.convert(planes, landing.columns, scratch)
}

/// Land one Rust producer's decoded frame and commit it, 1b step 6. The
/// frame is already in linear memory, [`Buffers::planes`], so it skips the
/// copy slot entirely and takes the same convert tail as [`land_frame`],
/// then the same private commit, so the convert and commit code exists
/// once. Everything here is synchronous and the worker calls
/// `publishCpuConvertedRgb` on the committed frame as it does for every
/// video frame.
///
/// # Errors
///
/// The planes' layout refusal, the conversion's refusals, and
/// [`VideoRefusal::Commit`] for a refused commit.
#[cfg(feature = "mpeg2-worker")]
pub(crate) fn land_planes(
    session: &mut crate::session::Session,
    source: &VideoSource,
    buffers: &mut Buffers,
    landing: Landing,
) -> Result<(), VideoRefusal> {
    // Slice D: a MONOCHROME2 source's frame is its decoded Y plane alone,
    // so the landing commits one exact f32 per stored byte and no YBR
    // conversion runs. The chroma was decoded, because prediction needs
    // it, and dropped at the crop.
    if source.monochrome2() {
        return land_luma(session, buffers, &landing);
    }
    let Buffers {
        words,
        scratch,
        planes: decoded,
    } = buffers;
    let planes = build_planes(
        words,
        decoded,
        source,
        PlaneFormat::I420,
        landing.columns,
        landing.rows,
    )?;
    convert_tail(source, scratch, &planes, &landing)?;
    commit_converted(session, scratch, landing)
}

/// The MONOCHROME2 landing, slice D: the decoded tight crop's Y plane is
/// the frame, `columns * rows` stored bytes, each committed as the one
/// exact `f32` per pixel a session's mono shape admits, a `u8` to `f32`
/// being exact. There is no YBR transform and no range expansion, so
/// studio black stays stored value 16 and the window decides the display
/// at draw time, through the session's monochrome CPU route.
///
/// # Errors
///
/// [`VideoRefusal::CodedSize`] when the shape does not fit the wire, and
/// [`VideoRefusal::Commit`] for a refused commit.
#[cfg(feature = "mpeg2-worker")]
fn land_luma(
    session: &mut crate::session::Session,
    buffers: &mut Buffers,
    landing: &Landing,
) -> Result<(), VideoRefusal> {
    let pixels = landing
        .columns
        .checked_mul(landing.rows)
        .ok_or(VideoRefusal::CodedSize)?;
    let luma = buffers.planes.get(..pixels).ok_or(VideoRefusal::Format)?;
    let columns = u32::try_from(landing.columns).map_err(|_| VideoRefusal::Format)?;
    let rows = u32::try_from(landing.rows).map_err(|_| VideoRefusal::Format)?;
    let target = u32::try_from(landing.target).map_err(|_| VideoRefusal::OutOfRange)?;
    let len = pixels
        .checked_mul(LUMA_BYTES)
        .and_then(|len| u32::try_from(len).ok())
        .ok_or(VideoRefusal::CodedSize)?;
    let address = session.alloc(len);
    if address == 0 {
        return Err(VideoRefusal::CodedSize);
    }
    let ticket = session.bulk_ticket();
    let Some(slot) = session.bulk_mut(address) else {
        let _released = session.release_bulk(ticket);
        return Err(VideoRefusal::Commit);
    };
    for (sample, byte) in slot.chunks_exact_mut(LUMA_BYTES).zip(luma.iter()) {
        sample.copy_from_slice(&f32::from(*byte).to_le_bytes());
    }
    let meta = crate::session::FrameMeta {
        viewport: u32::from(session.viewport().id()),
        columns,
        rows,
        generation: 0,
    };
    let committed = session.commit_selected_frame(ticket, len, meta, target, landing.epoch);
    // The same slot discipline `commit_converted` keeps: a refused commit
    // releases its slot itself except on a stale ticket, and a ticket that
    // is no longer current releases nothing, so the slot is free on every
    // refusal.
    let _released = session.release_bulk(ticket);
    committed.map_err(|_| VideoRefusal::Commit)
}

/// Commit converted pixels as the frame at the landing's sample index,
/// writing them straight into the slot the commit takes.
fn commit_converted(
    session: &mut crate::session::Session,
    pixels: &[Rgb],
    landing: Landing,
) -> Result<(), VideoRefusal> {
    let columns = u32::try_from(landing.columns).map_err(|_| VideoRefusal::Format)?;
    let rows = u32::try_from(landing.rows).map_err(|_| VideoRefusal::Format)?;
    let target = u32::try_from(landing.target).map_err(|_| VideoRefusal::OutOfRange)?;
    let len = pixels
        .len()
        .checked_mul(RGB_BYTES)
        .and_then(|len| u32::try_from(len).ok())
        .ok_or(VideoRefusal::CodedSize)?;
    let address = session.alloc(len);
    if address == 0 {
        return Err(VideoRefusal::CodedSize);
    }
    let ticket = session.bulk_ticket();
    let Some(slot) = session.bulk_mut(address) else {
        let _released = session.release_bulk(ticket);
        return Err(VideoRefusal::Commit);
    };
    write_rgb(pixels, slot);
    let meta = crate::session::FrameMeta {
        viewport: u32::from(session.viewport().id()),
        columns,
        rows,
        generation: 0,
    };
    let committed = session.commit_selected_frame(ticket, len, meta, target, landing.epoch);
    // A refused commit releases its slot itself except on a stale ticket,
    // and a ticket that is no longer current releases nothing, so this
    // leaves the slot free on every refusal.
    let _released = session.release_bulk(ticket);
    committed.map_err(|_| VideoRefusal::Commit)
}

/// Bytes per converted pixel: three little endian `f32` samples.
const RGB_BYTES: usize = 3 * core::mem::size_of::<f32>();

/// Bytes per committed MONOCHROME2 pixel, slice D: one little endian
/// `f32` sample, the stored Y value exactly. Only the mpeg2 build's luma
/// landing names it, so the plain build compiles none of it.
#[cfg(feature = "mpeg2-worker")]
const LUMA_BYTES: usize = core::mem::size_of::<f32>();

/// Write pixels as interleaved little endian `f32` R, G and B, the form a
/// session commits. `out` holds exactly [`RGB_BYTES`] per pixel.
fn write_rgb(pixels: &[Rgb], out: &mut [u8]) {
    for (pixel, bytes) in pixels.iter().zip(out.chunks_exact_mut(RGB_BYTES)) {
        for (channel, sample) in bytes
            .chunks_exact_mut(core::mem::size_of::<f32>())
            .zip([pixel.r, pixel.g, pixel.b])
        {
            channel.copy_from_slice(&sample.to_le_bytes());
        }
    }
}

/// Install a stack of one key per sample and return the new epoch, so the
/// viewport's own slice index is the sample index and the existing frame
/// events carry it. The series id is 0, because the video frames of one open
/// stream are the only frames the stack holds.
///
/// # Errors
///
/// [`VideoRefusal::CodedSize`] when the keys do not fit the bulk slot or the
/// session refuses the stack.
pub fn configure_stack_of(
    session: &mut crate::session::Session,
    samples: usize,
) -> Result<u32, VideoRefusal> {
    const KEY_BYTES: usize = 16;
    let len = samples
        .checked_mul(KEY_BYTES)
        .and_then(|len| u32::try_from(len).ok())
        .ok_or(VideoRefusal::CodedSize)?;
    let address = session.alloc(len);
    if address == 0 {
        return Err(VideoRefusal::CodedSize);
    }
    let ticket = session.bulk_ticket();
    let Some(slot) = session.bulk_mut(address) else {
        let _released = session.release_bulk(ticket);
        return Err(VideoRefusal::CodedSize);
    };
    for (index, key) in slot.chunks_exact_mut(KEY_BYTES).enumerate() {
        let Ok(index) = u32::try_from(index) else {
            let _released = session.release_bulk(ticket);
            return Err(VideoRefusal::CodedSize);
        };
        // Series 0 and frame offset 0 are the zero bytes the slot already
        // holds, and the last four bytes are the sample index.
        if let Some(frame) = key.get_mut(12..KEY_BYTES) {
            frame.copy_from_slice(&index.to_le_bytes());
        }
    }
    session
        .configure_stack(ticket, len)
        .map_err(|_| VideoRefusal::CodedSize)
}

/// The planes of one tight copy, sliced per the WebCodecs layout rule.
///
/// `words` receives the 10-bit form's samples and must outlive the planes,
/// which is why the caller passes it beside the copy it owns.
///
/// # Errors
///
/// [`VideoRefusal::Format`] when the layout does not fit the copy.
pub fn build_planes<'a>(
    words: &'a mut Vec<u16>,
    copy: &'a [u8],
    _source: &VideoSource,
    format: PlaneFormat,
    columns: usize,
    rows: usize,
) -> Result<VideoPlanes<'a>, VideoRefusal> {
    // Layout is independent of the source. The wrapper preserves the library's
    // format refusal, while allocation admission has its own existing size code.
    video_planes_from_copy(words, copy, format, columns, rows).map_err(|error| match error {
        PixelError::AllocationRefused => VideoRefusal::CodedSize,
        _ => VideoRefusal::Format,
    })
}

/// A decoder failure's sentence from the `DOMException` the browser raised,
/// S2: its `name` and `message` when it carries them, so every decoder
/// refusal names its cause.
#[must_use]
pub fn decoder_sentence(name: Option<&str>, message: Option<&str>) -> String {
    let name = name.filter(|name| !name.is_empty());
    let message = message.filter(|message| !message.is_empty());
    match (name, message) {
        (Some(name), Some(message)) => format!("{name}: {message}"),
        (Some(text), None) | (None, Some(text)) => text.to_owned(),
        (None, None) => "the decoder failed without a sentence".to_owned(),
    }
}

/// The plane format the decoder's own string names. Any other string is a
/// refusal, [`VideoRefusal::Format`].
#[must_use]
pub fn plane_format(named: &str) -> Option<PlaneFormat> {
    match named {
        "I420" => Some(PlaneFormat::I420),
        "NV12" => Some(PlaneFormat::Nv12),
        "I420P10" => Some(PlaneFormat::I420P10),
        _ => None,
    }
}

/// Native reservation captured by one Folder show before any copy await.
#[cfg(any(test, all(target_arch = "wasm32", feature = "video-worker")))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct FolderShow {
    slot: u32,
    issue: u64,
}

#[cfg(any(test, all(target_arch = "wasm32", feature = "video-worker")))]
impl FolderShow {
    fn new(slot: u32, issue: f64) -> Result<Self, VideoRefusal> {
        if slot > 8
            || !issue.is_finite()
            || issue.fract().abs() > 0.0
            || !(1.0..=9_007_199_254_740_991.0).contains(&issue)
        {
            return Err(VideoRefusal::Format);
        }
        // The validated positive integer has an exact 53-bit significand.
        // Extract it without a narrowing float cast or a string allocation.
        let bits = issue.to_bits();
        let shift =
            u32::try_from(1075 - ((bits >> 52) & 0x7ff)).map_err(|_| VideoRefusal::Format)?;
        let issue = ((bits & ((1_u64 << 52) - 1)) | (1_u64 << 52)) >> shift;
        Ok(Self { slot, issue })
    }
}

/// The Folder transport's strict tight layout, separate from library policy.
#[cfg(any(test, all(target_arch = "wasm32", feature = "video-worker")))]
#[derive(Debug)]
struct FolderCopyLayout {
    format: PlaneFormat,
    columns: u32,
    rows: u32,
    payload: u32,
    total: u32,
}

#[cfg(any(test, all(target_arch = "wasm32", feature = "video-worker")))]
impl FolderCopyLayout {
    fn new(
        format: PlaneFormat,
        columns: usize,
        rows: usize,
        allocation: u32,
        bits_stored: u16,
        visible: (usize, usize),
    ) -> Result<Self, VideoRefusal> {
        if columns == 0
            || rows == 0
            || !columns.is_multiple_of(2)
            || !rows.is_multiple_of(2)
            || (columns, rows) != visible
            || columns > 65_536
        {
            return Err(VideoRefusal::Format);
        }
        let pixels = columns.checked_mul(rows).ok_or(VideoRefusal::CodedSize)?;
        let pixels = u64::try_from(pixels).map_err(|_| VideoRefusal::CodedSize)?;
        if pixels > MAX_PIXELS || pixels > MAX_CONVERTED_PIXELS {
            return Err(VideoRefusal::CodedSize);
        }
        let depth = if format == PlaneFormat::I420P10 {
            10
        } else {
            8
        };
        if depth != bits_stored {
            return Err(VideoRefusal::BitsStored { bits_stored, depth });
        }
        let payload = video_plane_layout(format, columns, rows)
            .map_err(|_| VideoRefusal::CodedSize)?
            .required_bytes();
        let payload = u32::try_from(payload).map_err(|_| VideoRefusal::CodedSize)?;
        if payload != allocation {
            return Err(VideoRefusal::Format);
        }
        Ok(Self {
            format,
            columns: u32::try_from(columns).map_err(|_| VideoRefusal::CodedSize)?,
            rows: u32::try_from(rows).map_err(|_| VideoRefusal::CodedSize)?,
            payload,
            total: payload.checked_add(48).ok_or(VideoRefusal::CodedSize)?,
        })
    }

    fn header(&self, show: FolderShow, sample: u32, epoch: u32) -> [u8; 48] {
        let mut bytes = [0; 48];
        let format = match self.format {
            PlaneFormat::I420 => 1,
            PlaneFormat::Nv12 => 2,
            PlaneFormat::I420P10 => 3,
        };
        let low = u32::try_from(show.issue & u64::from(u32::MAX)).unwrap_or(0);
        let high = u32::try_from(show.issue >> 32).unwrap_or(0);
        for (chunk, value) in bytes.chunks_exact_mut(4).zip([
            0x3146_564f,
            1,
            low,
            high,
            show.slot,
            sample,
            format,
            self.columns,
            self.rows,
            self.payload,
            epoch,
            0,
        ]) {
            chunk.copy_from_slice(&value.to_le_bytes());
        }
        bytes
    }
}

/// The pixel count one converted frame has, from its luma plane length,
/// which the tight copy of a visible rectangle makes exactly
/// `columns * rows`.
fn destination_len(planes: &VideoPlanes<'_>) -> Result<usize, VideoRefusal> {
    let luma = match planes {
        VideoPlanes::I420 { y, .. } | VideoPlanes::Nv12 { y, .. } => y.len(),
        VideoPlanes::I420P10 { y, .. } => y.len(),
    };
    if luma == 0 {
        return Err(VideoRefusal::Format);
    }
    Ok(luma)
}

/// The random access point a decode of the picture at `decode_index`
/// starts from, over one byte of the head facts per decode position, D2.
///
/// A RASL picture belongs to the IRAP before it in decode order, which drops
/// it when the decode starts there. Only a CRA reached from an earlier
/// random access point keeps it, H.265 8.1.3 with NoRaslOutputFlag 0, so the
/// decode opens at the random access point before that CRA. A BLA drops its
/// RASL pictures wherever the decode started, and a CRA that follows an end
/// of sequence NAL unit has `NoRaslOutputFlag` 1 and drops them in every
/// decode, so both are refused by name.
fn random_access_in(heads: &[u8], decode_index: usize) -> Result<usize, VideoRefusal> {
    let own = start_point_in(heads, decode_index)?;
    let head = |position: usize| heads.get(position).copied().unwrap_or(0);
    if head(decode_index) & HEAD_RASL == 0 {
        return Ok(own);
    }
    if head(own) & HEAD_CRA == 0 || head(own) & HEAD_EOS_CRA != 0 {
        return Err(VideoRefusal::NoStartBeforeRasl);
    }
    own.checked_sub(1)
        .and_then(|before| start_point_in(heads, before).ok())
        .ok_or(VideoRefusal::NoStartBeforeRasl)
}

/// The nearest decode position at or before `decode_index` whose picture
/// starts a decode, or the no-random-access refusal.
fn start_point_in(heads: &[u8], decode_index: usize) -> Result<usize, VideoRefusal> {
    (0..=decode_index)
        .rev()
        .find(|&position| {
            heads
                .get(position)
                .is_some_and(|head| head & HEAD_STARTS != 0)
        })
        .ok_or(VideoRefusal::NoRandomAccess)
}

/// The backstop's floor for a stream whose frame duration it cannot read,
/// Q2. A bare elementary stream's presentation times are positions, not
/// ticks, so its duration is unknowable and the bound floors here.
pub const BACKSTOP_FLOOR_MS: u64 = 100;

/// The backstop's overall ceiling is this multiple of the bound, R13, so a
/// show whose queue never drains still flushes instead of waiting forever.
/// A real span is the stream's group of pictures. The tick is half the
/// bound, one frame duration when the bound is two of them, so a group of
/// G frames drained one chunk per tick takes G ticks, and the bound's own
/// flush comes one tick after the drain, at G plus 1, the drain's own tick
/// counting toward the bound. Eight bounds are sixteen ticks, which covers
/// a group of fifteen frames with the bound's own flush at the tick after
/// its drain, and a longer group takes the ceiling flush mid-drain, which
/// R13 accepts and whose group-start re-decode cost Q2 records
/// under AC25 when that row is measured.
pub(crate) const BACKSTOP_CEILING_MULTIPLE: u64 = 8;

/// The largest reorder depth the plan models, H.264 A.3.1 item h with
/// Table A-1's level cap of 16, the larger of the two standards' decoded
/// picture buffer bounds. A backstop flush never raises the depth past it.
const MAX_DPB_FRAMES: usize = 16;

/// One tick of the backstop, R10. The glue and the native fake both call
/// this, so the decision exists once and a mutant in it dies natively.
///
/// `received` says the show's target frame arrived and its copy is in
/// flight, which is never flushed over. `drained` says the decoder's queue
/// reached zero. `since_queued` is the elapsed time since the show's span
/// was queued and `since_drained` the elapsed time since the queue
/// drained, in the tick unit the caller counts. The bounded wait ends in a
/// flush once `bound` has elapsed drained, and the overall ceiling
/// `ceiling`, counted since the span was queued, flushes whether or not
/// the queue drained, R13.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackstopDecision {
    /// Keep waiting.
    Wait,
    /// The show resolved or its copy is in flight, so the backstop returns.
    Return,
    /// Flush the decoder and settle the show by the flush's own rule.
    Flush,
}

#[must_use]
pub fn backstop_decision(
    received: bool,
    drained: bool,
    since_queued: u64,
    since_drained: u64,
    bound: u64,
    ceiling: u64,
) -> BackstopDecision {
    if received {
        return BackstopDecision::Return;
    }
    if since_queued >= ceiling {
        return BackstopDecision::Flush;
    }
    if !drained {
        return BackstopDecision::Wait;
    }
    if since_drained >= bound {
        BackstopDecision::Flush
    } else {
        BackstopDecision::Wait
    }
}

/// The backstop's clock, R14: the tick accumulation of one show's wait and
/// the decision each tick returns, owned here so the glue and the native
/// driver drive the same clock and a mutant in the accumulation or in the
/// decision dies natively. The glue awaits a `setTimeout` tick of
/// [`Self::tick_ms`] and consults [`Self::tick`], and the native driver
/// ticks its fake decoder and consults the same.
#[derive(Debug, Clone, Copy)]
pub struct BackstopClock {
    tick_ms: u64,
    bound: u64,
    ceiling: u64,
    since_queued: u64,
    since_drained: u64,
}

impl BackstopClock {
    /// A clock over one show's bound and ceiling, ticking at half the
    /// bound, the glue's own shape, so a bound of two ticks flushes on the
    /// tick after the queue drains, the drain's own tick counting toward
    /// the bound.
    #[must_use]
    pub fn new(bound: u64, ceiling: u64) -> Self {
        Self {
            tick_ms: (bound / 2).max(1),
            bound,
            ceiling,
            since_queued: 0,
            since_drained: 0,
        }
    }

    /// The tick interval in milliseconds the caller awaits.
    #[must_use]
    pub const fn tick_ms(&self) -> u64 {
        self.tick_ms
    }

    /// One tick of the show's wait: the elapsed times advance one tick,
    /// the drained wait resetting on a tick where the queue is busy, and
    /// the decision that follows returns. `received` says the show's
    /// target frame arrived and its copy is in flight, which is never
    /// flushed over, and `drained` says the decoder's queue reached zero.
    pub fn tick(&mut self, received: bool, drained: bool) -> BackstopDecision {
        self.since_queued = self.since_queued.saturating_add(self.tick_ms);
        if drained {
            self.since_drained = self.since_drained.saturating_add(self.tick_ms);
        } else {
            self.since_drained = 0;
        }
        backstop_decision(
            received,
            drained,
            self.since_queued,
            self.since_drained,
            self.bound,
            self.ceiling,
        )
    }
}

/// The stream's own reorder depth: the largest number of frames that precede
/// any frame in decode order and follow it in presentation order, H.264
/// E.2.1's `max_num_reorder_frames` read from the table rather than from the
/// stream's signalled value.
///
/// One pass in decode order over a Fenwick tree of the presentation indices
/// seen so far, so the count for each frame is the number already seen
/// minus those at or below its own presentation index.
fn table_reorder_depth(decode_to_presentation: &[u32]) -> usize {
    let len = decode_to_presentation.len();
    let mut tree = vec![0_usize; len + 1];
    let mut deepest = 0;
    for (seen, &presentation) in decode_to_presentation.iter().enumerate() {
        let Ok(presentation) = usize::try_from(presentation) else {
            continue;
        };
        // The count of seen presentations at or below this one.
        let mut at_or_below = 0;
        let mut index = presentation.saturating_add(1).min(len);
        while index > 0 {
            at_or_below += tree.get(index).copied().unwrap_or(0);
            index &= index - 1;
        }
        deepest = deepest.max(seen.saturating_sub(at_or_below));
        let mut index = presentation.saturating_add(1);
        while index <= len {
            if let Some(count) = tree.get_mut(index) {
                *count += 1;
            }
            index += index & index.wrapping_neg();
        }
    }
    deepest
}

/// F-239's display scale, `n - 8` for `n` Bits Stored.
fn display_scale(bits_stored: u16) -> DisplayScale {
    DisplayScale::from_bits(bits_stored).unwrap_or(DisplayScale::IDENTITY)
}

/// The presentation index a frame's timestamp names, or [`usize::MAX`]
/// when it names none. The queue stamps each chunk with the presentation
/// index times a million microseconds, exact in f64 below the table's 2^21
/// samples, and the read divides by the same million, so index 4295 reads
/// back at 4295000000, past a u32 of microseconds, and the table bound of
/// 2^21 samples is the largest stamp accepted, D3.
///
/// The index is found by binary search over the table's own bound, the
/// same no-cast shape `byte_from_channel` uses for a channel byte, so the
/// float never narrows through an `as`.
#[must_use]
pub fn presentation_of_timestamp_f64(timestamp: f64) -> usize {
    // 2^21 samples times a million microseconds, the table's own bound.
    const MAX_STAMP: f64 = 2_097_152_000_000.0;
    // The index bound, which fits a u32 with room to spare.
    const MAX_INDEX: u32 = (1 << 21) - 1;
    if !timestamp.is_finite() || !(0.0..MAX_STAMP).contains(&timestamp) {
        return usize::MAX;
    }
    let floored = timestamp.floor();
    let mut low: u32 = 0;
    let mut high: u32 = MAX_INDEX + 1;
    while low < high {
        let mid = low + (high - low) / 2;
        // mid is below the table's 2^21 samples, so this product is an
        // integer below 2^53 and exact in f64.
        if f64::from(mid) * 1_000_000.0 <= floored {
            low = mid + 1;
        } else {
            high = mid;
        }
    }
    // The stamp is exactly an index times a million, so the search lands
    // on it and the one past is only the loop's own bound.
    usize::try_from(low - 1).unwrap_or(usize::MAX)
}

/// One stable name for a [`PixelError`], the sentence the refusal carries.
fn error_structure(error: &PixelError) -> &'static str {
    match error {
        PixelError::UnsupportedMatrixCoefficients(_) => "matrix_coefficients is outside the set",
        PixelError::VideoPlanesRequired => "the transform is not the 4:2:0 video space",
        PixelError::VideoDepthMismatch => "the frame depth disagrees with Bits Stored",
        PixelError::SubsampledChromaAlignment => "the frame is not a whole number of blocks",
        PixelError::SourceLength => "a plane's length does not match the frame",
        _ => "the colour transform refused the frame",
    }
}

fn container_name(container: VideoContainer) -> &'static str {
    match container {
        VideoContainer::Mp4 => "mp4",
        VideoContainer::MpegTs => "mpeg-ts",
        VideoContainer::AnnexB => "annex-b",
        VideoContainer::Mpeg2Es => "mpeg2-es",
        VideoContainer::ProgramStream => "mpeg-ps",
        VideoContainer::BarePes => "mpeg-pes",
    }
}

fn colour_source_name(source: ocelli_codec::video::ColourSource) -> &'static str {
    match source {
        ocelli_codec::video::ColourSource::Vui => "vui",
        ocelli_codec::video::ColourSource::SequenceDisplayExtension => "sequence-display-extension",
        ocelli_codec::video::ColourSource::ColrBox => "colr",
    }
}

/// Decimal digits of a `u64`, the only numbers the metadata has. A `u64`
/// has at most 20 digits, so the fixed buffer never fills and the `get_mut`
/// below is only the checked form of an index that cannot be out of range.
fn push_number(out: &mut Vec<u8>, value: u64) {
    let mut buffer = [0_u8; 20];
    let mut length = 0_usize;
    let mut remaining = value;
    while let Some(slot) = buffer.get_mut(length) {
        *slot = u8::try_from(remaining % 10).unwrap_or(b'0');
        length += 1;
        remaining /= 10;
        if remaining == 0 {
            break;
        }
    }
    for index in (0..length).rev() {
        let digit = buffer.get(index).copied().unwrap_or(b'0');
        // `digit` is one decimal below ten, so the ASCII offset is in range.
        out.push(b'0' + (digit % 10));
    }
}

/// Signed decimal digits, for the presentation times.
fn push_i64(out: &mut Vec<u8>, value: i64) {
    if value < 0 {
        out.push(b'-');
        push_number(out, value.unsigned_abs());
    } else {
        push_number(out, u64::try_from(value).unwrap_or(u64::MAX));
    }
}

/// The count of samples as digits. A table is bounded by
/// `MAX_TABLE_SAMPLES`, far below a `u64`.
fn samples_as_u64(count: usize) -> u64 {
    u64::try_from(count).unwrap_or(u64::MAX)
}

fn push_string(out: &mut Vec<u8>, value: &str) {
    out.push(b'"');
    for byte in value.bytes() {
        // A quote or a backslash in a name this module wrote would be a bug
        // here and not a caller's text, so the escape names neither and
        // keeps the writer total.
        match byte {
            b'"' | b'\\' => out.push(b'?'),
            _ => out.push(byte),
        }
    }
    out.push(b'"');
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;

    use ocelli_pixel::{Rgb, VideoPlanes};

    use super::{
        BackstopClock, BackstopDecision, Buffers, Chunk, ChunkType, DecodeTarget, DecoderConfig,
        FlushMoment, FlushVerdict, FrameGeometry, HEAD_CRA, HEAD_EOS_CRA, HEAD_RASL, HEAD_STARTS,
        Landing, OutputAction, OwnedInput, Plan, PlaneFormat, VideoOutcome, VideoRefusal,
        VideoSource, Waits, backstop_decision, claim_owned_bytes, configure_stack_of, copy_extent,
        decoder_sentence, disagreement_records, instance_refusal, land_frame, on_output,
        owned_input_of_kind, prepare_owned, presentation_of_timestamp_f64, queue, random_access_in,
        table_reorder_depth,
    };
    use ocelli_codec::video::{VideoCodec, demux};
    use ocelli_dicom::{PreparedVideoError, VideoInstanceDeclarations};

    /// H.264 High Profile Level 4.1, PS3.6 Table A-1, the clip's own syntax.
    const H264_HIGH_41: &str = "1.2.840.10008.1.2.4.102";

    // Pure byte-writer fixture, no host encoder. H.264 7.3.2.2 and
    // AVCDecoderConfigurationRecord's PPS array: PPS0 and PPS1 both precede
    // first use in avcC. The second IDR uses PPS1 and carries C.4.4 flag1.
    // Its SPS signals reorder bound4. The MP4 has one sample per picture,
    // no composition offsets, so sample4 is the second IDR and target0
    // waits in the model until the next group unless flushed before it.
    const MULTI_PPS_AVCC_CLIP: &[u8] = &[
        0x00, 0x00, 0x01, 0x87, 0x6d, 0x6f, 0x6f, 0x76, 0x00, 0x00, 0x01, 0x7f, 0x74, 0x72, 0x61,
        0x6b, 0x00, 0x00, 0x01, 0x77, 0x6d, 0x64, 0x69, 0x61, 0x00, 0x00, 0x00, 0x20, 0x6d, 0x64,
        0x68, 0x64, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x32, 0x00, 0x00, 0x00, 0x18, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x20,
        0x68, 0x64, 0x6c, 0x72, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x76, 0x69, 0x64,
        0x65, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x01, 0x2f, 0x6d, 0x69, 0x6e, 0x66, 0x00, 0x00, 0x01, 0x27, 0x73, 0x74, 0x62, 0x6c, 0x00,
        0x00, 0x00, 0x93, 0x73, 0x74, 0x73, 0x64, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01,
        0x00, 0x00, 0x00, 0x83, 0x61, 0x76, 0x63, 0x31, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x2d,
        0x61, 0x76, 0x63, 0x43, 0x01, 0x64, 0x00, 0x28, 0xff, 0xe1, 0x00, 0x0c, 0x67, 0x64, 0x00,
        0x28, 0xac, 0xd1, 0x44, 0x26, 0x80, 0x5e, 0x52, 0xc0, 0x02, 0x00, 0x04, 0x68, 0xce, 0x38,
        0x80, 0x00, 0x04, 0x68, 0x53, 0x8e, 0x20, 0xfd, 0xf8, 0xf8, 0x00, 0x00, 0x00, 0x00, 0x18,
        0x73, 0x74, 0x74, 0x73, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00,
        0x0c, 0x00, 0x00, 0x02, 0x00, 0x00, 0x00, 0x00, 0x44, 0x73, 0x74, 0x73, 0x7a, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x0c, 0x00, 0x00, 0x00, 0x09, 0x00,
        0x00, 0x00, 0x09, 0x00, 0x00, 0x00, 0x09, 0x00, 0x00, 0x00, 0x09, 0x00, 0x00, 0x00, 0x0a,
        0x00, 0x00, 0x00, 0x09, 0x00, 0x00, 0x00, 0x09, 0x00, 0x00, 0x00, 0x09, 0x00, 0x00, 0x00,
        0x0a, 0x00, 0x00, 0x00, 0x09, 0x00, 0x00, 0x00, 0x09, 0x00, 0x00, 0x00, 0x09, 0x00, 0x00,
        0x00, 0x1c, 0x73, 0x74, 0x73, 0x63, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00,
        0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x0c, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x14,
        0x73, 0x74, 0x63, 0x6f, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x01,
        0x8f, 0x00, 0x00, 0x00, 0x76, 0x6d, 0x64, 0x61, 0x74, 0x00, 0x00, 0x00, 0x05, 0x65, 0x88,
        0x84, 0x05, 0x56, 0x00, 0x00, 0x00, 0x05, 0x41, 0x9a, 0x24, 0x15, 0x58, 0x00, 0x00, 0x00,
        0x05, 0x01, 0x9e, 0x22, 0x8a, 0xac, 0x00, 0x00, 0x00, 0x05, 0x01, 0x9e, 0x26, 0x8a, 0xac,
        0x00, 0x00, 0x00, 0x06, 0x65, 0x88, 0x41, 0x45, 0x55, 0x80, 0x00, 0x00, 0x00, 0x05, 0x41,
        0x9a, 0x2c, 0x15, 0x58, 0x00, 0x00, 0x00, 0x05, 0x01, 0x9e, 0x2a, 0x8a, 0xac, 0x00, 0x00,
        0x00, 0x05, 0x01, 0x9e, 0x2e, 0x8a, 0xac, 0x00, 0x00, 0x00, 0x06, 0x65, 0x88, 0x41, 0x81,
        0x55, 0x80, 0x00, 0x00, 0x00, 0x05, 0x41, 0x9a, 0x34, 0x15, 0x58, 0x00, 0x00, 0x00, 0x05,
        0x01, 0x9e, 0x32, 0x8a, 0xac, 0x00, 0x00, 0x00, 0x05, 0x01, 0x9e, 0x36, 0x8a, 0xac,
    ];

    #[test]
    fn multi_pps_avcc_marks_discarding_idr() -> Result<(), String> {
        let source = VideoSource::open(MULTI_PPS_AVCC_CLIP.to_vec(), H264_HIGH_41, 8)
            .map_err(|error| format!("{error:?}"))?;
        assert_eq!(source.table().samples().len(), 12);
        assert_eq!(source.table().codec_config().reorder_frames, Some(4));
        assert!(
            source
                .table()
                .samples()
                .get(4)
                .is_some_and(|sample| sample.no_output_of_prior_pics),
            "the second configured PPS must expose its IDR's discard flag"
        );
        Ok(())
    }

    #[test]
    fn multi_pps_avcc_flushes_older_target_before_discarding_idr() -> Result<(), String> {
        let source = VideoSource::open(MULTI_PPS_AVCC_CLIP.to_vec(), H264_HIGH_41, 8)
            .map_err(|error| format!("{error:?}"))?;
        let plan = source.plan(0).map_err(|error| format!("{error:?}"))?;
        assert_eq!(
            plan.through_decode_index, 3,
            "queueing sample4 would discard the waiting target0"
        );
        assert!(
            plan.flush,
            "the waiting old target must be emitted before sample4"
        );
        Ok(())
    }

    /// MPEG2 Main Profile / Main Level, PS3.6 Table A-1.
    const MPEG2_MP_ML: &str = "1.2.840.10008.1.2.4.100";
    /// The shared `mpeg2_gop4.mp4` fixture's known first luma byte at
    /// sample 0. The clip is ffmpeg's `testsrc2` at 64 by 64, so no hand
    /// value exists, and this is the measured sample 0 luma the codec's
    /// session returns, held beside AC9's measured ffmpeg comparison in
    /// `docs/lld/codecs.md` and stable across
    /// `tests/mpeg2_session.rs`'s decode-order independence test.
    #[cfg(feature = "mpeg2-worker")]
    const MPEG2_SAMPLE0_Y: u8 = 78;
    /// The source epoch every native wait test shows under, D2.
    const TEST_EPOCH: u32 = 1;

    // Actual backstop/show_until composition, no browser or timing model:
    // callback settlement may precede the flush Promise continuation.
    // after_flush observes that completion, then the owning show consumes
    // its same result after its already-resolved waiter. No newer show,
    // epoch or generation is introduced in either completed case.
    #[test]
    fn backstop_flush_observation_preserves_the_owning_show_success() {
        let mut waits = Waits::<u8>::default();
        assert!(waits.begin(TEST_EPOCH, 1).is_empty());
        waits.arm(TEST_EPOCH, 1, 7);
        waits.receive(TEST_EPOCH, 1);
        assert_eq!(waits.settle(TEST_EPOCH, 1, Ok(())), vec![7]);
        // The backstop's match returns unit success to show_until. That
        // caller then takes the wait's result, not a second decoder result.
        let backstop = match waits.after_flush(TEST_EPOCH, 1) {
            FlushVerdict::Settled(outcome) => outcome,
            FlushVerdict::AwaitCopy => Ok(()),
        };
        assert_eq!(backstop, Ok(()));
        assert!(
            !waits.may_commit(TEST_EPOCH, 1),
            "completed publication cannot commit again"
        );
        assert!(
            !waits.has_outstanding(),
            "flush observation cannot reopen a completed show"
        );
        let answer = waits
            .take(TEST_EPOCH, 1)
            .unwrap_or(Err(VideoRefusal::Superseded));
        assert_eq!(
            answer,
            Ok(()),
            "a completed own show must not invent a newer request"
        );
        assert_eq!(
            waits.take(TEST_EPOCH, 1),
            None,
            "the owning consumer takes exactly once"
        );
    }

    #[test]
    fn backstop_flush_observation_preserves_the_owning_show_refusal() {
        let mut waits = Waits::<u8>::default();
        assert!(waits.begin(TEST_EPOCH, 1).is_empty());
        waits.arm(TEST_EPOCH, 1, 7);
        waits.receive(TEST_EPOCH, 1);
        let refusal = VideoRefusal::Decoder("labelled copy refusal".to_owned());
        assert_eq!(waits.settle(TEST_EPOCH, 1, Err(refusal.clone())), vec![7]);
        assert_eq!(
            waits.after_flush(TEST_EPOCH, 1),
            FlushVerdict::Settled(Err(refusal.clone()))
        );
        assert!(!waits.may_commit(TEST_EPOCH, 1));
        assert!(!waits.has_outstanding());
        assert_eq!(
            waits.take(TEST_EPOCH, 1),
            Some(Err(refusal)),
            "the owning wait retains its own refusal instead of being reopened or renamed"
        );
        assert_eq!(waits.take(TEST_EPOCH, 1), None);
    }

    #[test]
    fn backstop_flush_before_copy_settlement_waits_for_the_same_copy_once() {
        let mut waits = Waits::<u8>::default();
        assert!(waits.begin(TEST_EPOCH, 1).is_empty());
        waits.arm(TEST_EPOCH, 1, 7);
        waits.receive(TEST_EPOCH, 1);
        assert_eq!(waits.after_flush(TEST_EPOCH, 1), FlushVerdict::AwaitCopy);
        assert!(waits.may_commit(TEST_EPOCH, 1));
        assert_eq!(waits.settle(TEST_EPOCH, 1, Ok(())), vec![7]);
        assert!(
            waits.settle(TEST_EPOCH, 1, Ok(())).is_empty(),
            "one copy wakes once"
        );
        assert_eq!(waits.take(TEST_EPOCH, 1), Some(Ok(())));
        assert_eq!(waits.take(TEST_EPOCH, 1), None);
    }

    /// JPEG Baseline, a still-image syntax outside the stream route.
    const JPEG_BASELINE: &str = "1.2.840.10008.1.2.4.50";

    /// The tolerance of the AC7 fixture, `crates/ocelli-pixel/tests/color.rs`.
    const TOLERANCE: f32 = 1.0e-4;

    /// h264_gop12.mp4, the demux slice's AC3 fixture, shared from
    /// `crates/ocelli-codec/tests/fixtures/video` so both crates judge the
    /// same bytes. It is 60 frames of 64 by 64 High profile H.264 written by
    /// that directory's `generate_video.py` with
    /// `keyint=12:min-keyint=12:scenecut=0:bframes=2:threads=1`.
    fn gop12_stream() -> Vec<u8> {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../ocelli-codec/tests/fixtures/video/h264_gop12.mp4");
        let read = std::fs::read(path);
        assert!(read.is_ok(), "the shared demux fixture is readable");
        read.unwrap_or_default()
    }

    /// h264_opengop.mp4, the open group of pictures clip, whose `stss`
    /// marks a non-IDR I picture the stream's own NAL types refuse as a
    /// start point.
    fn opengop_stream() -> Vec<u8> {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../ocelli-codec/tests/fixtures/video/h264_opengop.mp4");
        let read = std::fs::read(path);
        assert!(read.is_ok(), "the shared demux fixture is readable");
        read.unwrap_or_default()
    }

    /// h264_sar.mp4, the anamorphic clip, 720 by 480 with SAR 8:9.
    fn sar_stream() -> Vec<u8> {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../ocelli-codec/tests/fixtures/video/h264_sar.mp4");
        let read = std::fs::read(path);
        assert!(read.is_ok(), "the shared demux fixture is readable");
        read.unwrap_or_default()
    }

    /// `h264_gop12.h264` with the parameter sets of every group after the
    /// first stripped, so the second group's start sample carries none
    /// in-band. The units are start code framed, and every SPS, nal_unit_type
    /// 7, or PPS, 8, after the clip's first coded picture is dropped, which
    /// is eight units, read back from the walk and asserted beside the count.
    fn annexb_without_repeated_parameter_sets() -> Vec<u8> {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../ocelli-codec/tests/fixtures/video/h264_gop12.h264");
        let read = std::fs::read(path);
        assert!(read.is_ok(), "the shared demux fixture is readable");
        let stream = read.unwrap_or_default();
        let mut starts = Vec::new();
        let mut position = 0usize;
        while let Some(found) = stream.get(position..).and_then(|rest| {
            rest.windows(4)
                .position(|window| window == [0, 0, 0, 1] || window.get(1..) == Some(&[0, 0, 1]))
        }) {
            let at = position + found;
            let begin = usize::from(stream.get(at) == Some(&0)) + at;
            starts.push(begin);
            position = at + 1;
        }
        let mut out = Vec::with_capacity(stream.len());
        let mut seen_picture = false;
        let mut dropped = 0_usize;
        for (index, begin) in starts.iter().enumerate() {
            let end = starts.get(index + 1).copied().unwrap_or(stream.len());
            let unit = stream.get(*begin..end).unwrap_or(&[]);
            // The header byte follows the three or four byte start code.
            let header = match unit {
                [0, 0, 0, 1, header, ..] => header & 0x1F,
                [0, 0, 1, header, ..] => header & 0x1F,
                _ => 0,
            };
            if (1..=5).contains(&header) {
                seen_picture = true;
            }
            if seen_picture && matches!(header, 7 | 8) {
                dropped += 1;
                continue;
            }
            out.extend_from_slice(unit);
        }
        assert_eq!(dropped, 8, "the clip repeats its parameter sets four times");
        out
    }

    /// mpeg2_gop4.mp4, the shared demux fixture the MPEG-2 seam tests open.
    fn mpeg2_stream() -> Vec<u8> {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../ocelli-codec/tests/fixtures/video/mpeg2_gop4.mp4");
        let read = std::fs::read(path);
        assert!(read.is_ok(), "the shared demux fixture is readable");
        read.unwrap_or_default()
    }

    fn opened_gop12(bits_stored: u16) -> VideoSource {
        match VideoSource::open(gop12_stream(), H264_HIGH_41, bits_stored) {
            Ok(source) => source,
            Err(refusal) => {
                unreachable!("the fixture opens at {bits_stored} bits: {refusal}")
            }
        }
    }

    /// The gop12 fixture's declared row, AC24's disagreement control: rows 63
    /// against the stream's visible 64 and 59 declared frames against the
    /// stream's 60 samples, with the colour declaration agreeing. Nothing
    /// else about the open changes.
    fn disagreeing_declarations() -> VideoInstanceDeclarations {
        VideoInstanceDeclarations {
            rows: 63,
            columns: 64,
            number_of_frames: 59,
            planar_configuration: Some(0),
            bits_allocated: 8,
            samples_per_pixel: 3,
        }
    }

    /// The raw route of the one shared preparation opens the fixture stream
    /// exactly as the compatibility entry always did, and the instance route
    /// of the same helper refuses a malformed body through the named
    /// Instance refusal 20, whose sentence is the provider's own safe parse
    /// class and whose code is the one later than NoOutput 19.
    #[test]
    fn prepare_owned_opens_raw_and_refuses_a_malformed_instance_by_name() {
        let raw = OwnedInput::Raw {
            uid: H264_HIGH_41.to_owned(),
            bits_stored: 8,
        };
        match prepare_owned(gop12_stream(), &raw) {
            Ok(source) => {
                assert_eq!(source.table().samples().len(), 60);
                assert!(!source.metadata_json().is_empty());
            }
            Err(refusal) => unreachable!("the raw route opens: {refusal}"),
        }
        let malformed = prepare_owned(vec![0; 200], &OwnedInput::Instance);
        match malformed {
            Err(VideoRefusal::Instance(sentence)) => {
                assert!(
                    sentence.starts_with("the Part 10 body did not parse"),
                    "the sentence is the parser's own class: {sentence}"
                );
            }
            other => unreachable!("a malformed instance refuses by name: {other:?}"),
        }
        assert_eq!(
            prepare_owned(vec![0; 200], &OwnedInput::Instance)
                .err()
                .map(|refusal| refusal.code()),
            Some(20)
        );
    }

    /// The session and one filled bulk slot, the claim tests' fixture.
    fn bulk_session(contents: &[u8]) -> (crate::session::Session, u32) {
        let viewport = match ocelli_viewport::commands::StackViewport::try_identity(7) {
            Ok(viewport) => viewport,
            Err(_) => unreachable!("the identity chain is in domain"),
        };
        let mut session = crate::session::Session::new(viewport);
        let address = session.alloc(u32::try_from(contents.len()).unwrap_or(0));
        assert_ne!(address, 0, "the slot is free");
        if let Some(slot) = session.bulk_mut(address) {
            slot.copy_from_slice(contents);
        }
        let ticket = session.bulk_ticket();
        (session, ticket)
    }

    /// A foreign ticket consumes nothing and advances nothing: no authority
    /// over the slot, and no authority to supersede a pending candidate by
    /// moving the shared intent.
    #[test]
    fn a_foreign_ticket_neither_consumes_nor_advances() {
        let (mut session, ticket) = bulk_session(&[1, 2, 3, 4]);
        let intent = std::cell::Cell::new(7_u64);
        let foreign = claim_owned_bytes(&mut session, &intent, ticket.wrapping_add(1), 4);
        assert_eq!(foreign, Err(VideoRefusal::Ticket));
        assert_eq!(intent.get(), 7, "the intent did not move");
        let second = std::cell::Cell::new(0_u64);
        let consumed = claim_owned_bytes(&mut session, &second, ticket, 4);
        assert_eq!(consumed, Ok(vec![1, 2, 3, 4]), "the slot was preserved");
    }

    /// An owned ticket whose length disagrees consumes the vector and has
    /// already advanced the intent when it refuses, so it retires an older
    /// pending candidate, and the last accepted source's stack epoch and
    /// committed samples are exactly what they were.
    #[test]
    fn an_owned_bad_length_consumes_and_advances_but_keeps_the_source() {
        // The accepted source first: the video open's own four-key stack,
        // then a scroll to index 3 and a 1 by 1 RGB sample committed
        // there, so the retained state is observable through the
        // session's own committed-frame predicate.
        let mut session = {
            let viewport = match ocelli_viewport::commands::StackViewport::try_identity(7) {
                Ok(viewport) => viewport,
                Err(_) => unreachable!("the identity chain is in domain"),
            };
            crate::session::Session::new(viewport)
        };
        assert!(session.bind_cpu(1.0, 1.0, 1.0).is_ok());
        let epoch = match configure_stack_of(&mut session, 4) {
            Ok(epoch) => epoch,
            Err(error) => unreachable!("the stack installs: {error:?}"),
        };
        // Command kind 11 is the scroll with a 4-byte step, 7 is this
        // viewport, and a step of 3 moves from the initial index to the
        // stack's last key.
        let mut scroll = 11_u16.to_le_bytes().to_vec();
        scroll.extend_from_slice(&7_u16.to_le_bytes());
        scroll.extend_from_slice(&4_u32.to_le_bytes());
        scroll.extend_from_slice(&3_i32.to_le_bytes());
        let scroll_len = u32::try_from(scroll.len()).unwrap_or(0);
        let (scroll_address, scroll_ticket) = {
            let address = session.alloc(scroll_len);
            if let Some(slot) = session.bulk_mut(address) {
                slot.copy_from_slice(&scroll);
            }
            (address, session.bulk_ticket())
        };
        let _ = scroll_address;
        assert_ne!(
            session.apply_commands(scroll_ticket, scroll_len),
            0,
            "the scroll applies"
        );
        assert_eq!(
            session.viewport().scroll().index(),
            Some(3),
            "the selection lands on the stack's last key"
        );
        // One pixel of RGB is three f32 samples.
        let meta = crate::FrameMeta {
            viewport: 7,
            columns: 1,
            rows: 1,
            generation: 0,
        };
        let mut sample = Vec::new();
        sample.extend_from_slice(&0.25_f32.to_le_bytes());
        sample.extend_from_slice(&0.5_f32.to_le_bytes());
        sample.extend_from_slice(&0.75_f32.to_le_bytes());
        let commit_ticket = {
            let address = session.alloc(12);
            if let Some(slot) = session.bulk_mut(address) {
                slot.copy_from_slice(&sample);
            }
            session.bulk_ticket()
        };
        let committed = session.commit_selected_frame(commit_ticket, 12, meta, 3, epoch);
        assert!(
            matches!(committed, Ok(())),
            "the sample commits under the accepted stack: {committed:?}"
        );
        assert!(
            session.has_committed_video_frame(3, epoch),
            "the accepted source is committed"
        );
        // Now the newer candidate's bytes, whose length disagrees.
        let candidate = {
            let address = session.alloc(4);
            if let Some(slot) = session.bulk_mut(address) {
                slot.copy_from_slice(&[1, 2, 3, 4]);
            }
            session.bulk_ticket()
        };
        let intent = std::cell::Cell::new(0_u64);
        let bad_length = claim_owned_bytes(&mut session, &intent, candidate, 5);
        assert_eq!(bad_length, Err(VideoRefusal::Ticket));
        assert_eq!(intent.get(), 1, "the intent advanced past the refusal");
        assert_eq!(
            session.take_bulk(candidate),
            None,
            "the vector was consumed"
        );
        // The retained state, asserted before any further mutation.
        assert!(
            session.has_committed_video_frame(3, epoch),
            "the accepted stack's committed sample stands"
        );
        assert_eq!(
            session.last_frame(),
            sample.as_slice(),
            "the committed RGB sample stands"
        );
    }

    /// A valid claim takes the bytes once and advances once.
    #[test]
    fn a_valid_claim_consumes_once_and_advances_once() {
        let (mut session, ticket) = bulk_session(&[9, 8, 7, 6]);
        let intent = std::cell::Cell::new(0_u64);
        let claimed = claim_owned_bytes(&mut session, &intent, ticket, 4);
        assert_eq!(claimed, Ok(vec![9, 8, 7, 6]));
        assert_eq!(intent.get(), 1);
        let replay = claim_owned_bytes(&mut session, &intent, ticket, 4);
        assert_eq!(replay, Err(VideoRefusal::Ticket));
        assert_eq!(intent.get(), 1, "the replay did not advance");
        let foreign = claim_owned_bytes(&mut session, &intent, ticket.wrapping_add(1), 4);
        assert_eq!(foreign, Err(VideoRefusal::Ticket));
        assert_eq!(intent.get(), 1, "the foreign ticket did not advance");
    }

    /// The intent counter wraps with zero mapped to one, so a claim never
    /// reads as the no-intent sentinel however long the worker ran.
    #[test]
    fn the_claim_intent_wraps_around_zero() {
        let (mut session, ticket) = bulk_session(&[1]);
        let intent = std::cell::Cell::new(u64::MAX);
        let claimed = claim_owned_bytes(&mut session, &intent, ticket, 1);
        assert_eq!(claimed, Ok(vec![1]));
        assert_eq!(intent.get(), 1, "u64::MAX wrapped to one, not zero");
    }

    /// The provider's typed classes map to the existing refusal numbers
    /// where the surface already names them, and everything else, parse,
    /// projection, extraction, attribute and layout, is the one Instance
    /// refusal carrying the provider's own sentence. No sentence carries an
    /// attribute value or an upstream dump, because the provider's own
    /// Display writes classes and tags only.
    #[test]
    fn instance_refusal_keeps_the_existing_numbers_and_names_the_rest() {
        assert_eq!(
            instance_refusal(&PreparedVideoError::NotVideoTransferSyntax),
            VideoRefusal::NotVideoTransferSyntax
        );
        assert_eq!(instance_refusal(&PreparedVideoError::Photometric).code(), 5);
        let attribute = instance_refusal(&PreparedVideoError::Attribute {
            group: 0x0028,
            element: 0x0008,
        });
        assert_eq!(attribute.code(), 20);
        assert!(matches!(attribute, VideoRefusal::Instance(_)));
        let parse = instance_refusal(&PreparedVideoError::NotEncapsulated);
        assert_eq!(parse.code(), 20);
        let sentence = match &parse {
            VideoRefusal::Instance(sentence) => sentence.as_str(),
            other => unreachable!("{other:?}"),
        };
        assert_eq!(
            sentence, "Pixel Data is absent or is not encapsulated",
            "the provider's own sentence, no tag dump"
        );
    }

    /// The operation-local outcome's JSON: a refusal carries accepted false,
    /// its code and its safe sentence, and no epoch and no metadata; an
    /// acceptance carries accepted true, code 0, the epoch it was installed
    /// under and its own metadata object. The shape is the worker's one
    /// result, read before its Promise settles.
    #[test]
    fn the_outcome_json_carries_the_own_result_once() {
        let utf8 = |bytes: Vec<u8>| String::from_utf8(bytes).unwrap_or_default();
        let refused = VideoOutcome::refused(20, "the Part 10 instance was refused: class".into());
        assert_eq!(refused.code(), 20);
        assert_eq!(
            utf8(refused.to_json()),
            "{\"accepted\":false,\"code\":20,\
             \"error\":\"the Part 10 instance was refused: class\"}"
        );
        let metadata = opened_gop12(8).metadata_json();
        let accepted = VideoOutcome::accepted(7, metadata.clone());
        assert_eq!(accepted.code(), 0);
        assert_eq!(
            utf8(accepted.to_json()),
            format!(
                "{{\"accepted\":true,\"code\":0,\"epoch\":7,\"metadata\":{}}}",
                utf8(metadata)
            )
        );
        // A sentence with the characters JSON must escape stays one string,
        // so a decoder sentence cannot break the result's shape.
        assert_eq!(
            utf8(VideoOutcome::refused(9, "a \"quoted\" \\ fail".into()).to_json()),
            "{\"accepted\":false,\"code\":9,\
             \"error\":\"a \\\"quoted\\\" \\\\ fail\"}"
        );
    }

    /// The disagreement records of the AC24 control row: the declared 63
    /// rows and 59 frames are reported against the stream's visible 64 and
    /// its 60 samples with basis stream, the agreeing colour declaration
    /// records nothing, and the whole list is empty when the declarations
    /// agree, which is why a raw open and an agreeing instance carry no
    /// field at all.
    #[test]
    fn the_disagreement_records_report_the_stream_and_the_syntax() {
        let table = match demux(&gop12_stream(), VideoCodec::H264) {
            Ok(table) => table,
            Err(error) => unreachable!("the fixture demuxes: {error:?}"),
        };
        let records = disagreement_records(
            &disagreeing_declarations(),
            8,
            table.codec_config(),
            table.samples().len(),
        );
        assert_eq!(
            records,
            vec![
                super::Disagreement {
                    field: "rows",
                    declared: 63,
                    expected: 64,
                    basis: "stream",
                },
                super::Disagreement {
                    field: "numberOfFrames",
                    declared: 59,
                    expected: 60,
                    basis: "stream",
                },
            ]
        );
        let agree = VideoInstanceDeclarations {
            rows: 64,
            columns: 64,
            number_of_frames: 60,
            planar_configuration: Some(0),
            bits_allocated: 8,
            samples_per_pixel: 3,
        };
        assert!(
            disagreement_records(&agree, 8, table.codec_config(), table.samples().len()).is_empty()
        );
        // A declared Planar Configuration 1 on a syntax whose declaration is
        // 0, and a declared Bits Allocated 16 on one whose declaration is 8,
        // are the readable syntax discrepancies, reported against the
        // syntax and never reinterpreted into the copy's layout.
        let planar_one = VideoInstanceDeclarations {
            rows: 64,
            columns: 64,
            number_of_frames: 60,
            planar_configuration: Some(1),
            bits_allocated: 8,
            samples_per_pixel: 3,
        };
        let records =
            disagreement_records(&planar_one, 8, table.codec_config(), table.samples().len());
        assert_eq!(
            records,
            vec![super::Disagreement {
                field: "planarConfiguration",
                declared: 1,
                expected: 0,
                basis: "syntax",
            }]
        );
        let allocated_sixteen = VideoInstanceDeclarations {
            rows: 64,
            columns: 64,
            number_of_frames: 60,
            planar_configuration: Some(0),
            bits_allocated: 16,
            samples_per_pixel: 3,
        };
        let records = disagreement_records(
            &allocated_sixteen,
            8,
            table.codec_config(),
            table.samples().len(),
        );
        assert_eq!(
            records,
            vec![super::Disagreement {
                field: "bitsAllocated",
                declared: 16,
                expected: 8,
                basis: "syntax",
            }]
        );
    }

    /// The metadata of an instance open carries the disagreement field when
    /// the declarations disagree and no field when they agree, and a raw
    /// open never carries one. The field sits beside the demuxed facts the
    /// shell already reads, and the stream's own extent stays the one the
    /// metadata publishes.
    #[test]
    fn the_instance_metadata_names_the_disagreements_once() {
        let raw = opened_gop12(8).metadata_json();
        assert!(
            !raw.windows(b"disagreements".len())
                .any(|w| w == b"disagreements"),
            "a raw open carries no disagreement field"
        );
        let instance = match VideoSource::open_with_declarations(
            gop12_stream(),
            H264_HIGH_41,
            8,
            Some(disagreeing_declarations()),
        ) {
            Ok(source) => source,
            Err(refusal) => unreachable!("the instance route opens: {refusal}"),
        };
        let json = String::from_utf8(instance.metadata_json()).unwrap_or_default();
        // The stream's own facts stay the published ones, and the instance's
        // disagreement records ride beside them.
        for expected in [
            "\"visibleWidth\":64",
            "\"visibleHeight\":64",
            "\"samples\":60",
            "{\"field\":\"rows\",\"declared\":63,\"expected\":64,\"basis\":\"stream\"}",
            "{\"field\":\"numberOfFrames\",\"declared\":59,\"expected\":60,\
             \"basis\":\"stream\"}",
        ] {
            assert!(json.contains(expected), "the metadata carries {expected}");
        }
        let agreeing = match VideoSource::open_with_declarations(
            gop12_stream(),
            H264_HIGH_41,
            8,
            Some(VideoInstanceDeclarations {
                rows: 64,
                columns: 64,
                number_of_frames: 60,
                planar_configuration: Some(0),
                bits_allocated: 8,
                samples_per_pixel: 3,
            }),
        ) {
            Ok(source) => source,
            Err(refusal) => unreachable!("the agreeing instance opens: {refusal}"),
        };
        let json = String::from_utf8(agreeing.metadata_json()).unwrap_or_default();
        assert!(
            !json.contains("disagreements"),
            "an agreeing instance carries no disagreement field: {json}"
        );
    }

    /// The decode index of every presentation frame of the fixture.
    ///
    /// Hand-derived, never read from the demuxer. The clip's `stts` gives
    /// every frame the same duration, so decode time is 512 ticks per decode
    /// position, and its `ctts` gives the composition offsets. Sorting the
    /// decode positions by decode time plus offset is the presentation
    /// order, whose inverse is this table. `ffprobe -show_packets` on the
    /// same file lists the packets in decode order, and ordering them by
    /// `pts` gives the same table up to the edit list's constant 1024 tick
    /// shift, which the stream route does not apply. The `stss` entries are
    /// one-based decode positions 1, 13, 25, 37 and 49, so the random access
    /// points sit at decode positions 0, 12, 24, 36 and 48 and at the same
    /// presentation positions. The per-group reorderings differ because
    /// x264's `b-adapt` chose them per group, so the table is data and not
    /// one formula.
    const DECODE_ORDER: [usize; 60] = [
        0, 2, 3, 1, 5, 4, 7, 6, 9, 10, 8, 11, 12, 14, 13, 15, 17, 18, 16, 20, 21, 19, 23, 22, 24,
        26, 25, 28, 27, 30, 29, 32, 33, 31, 35, 34, 36, 38, 37, 40, 39, 41, 42, 43, 44, 45, 46, 47,
        48, 50, 51, 49, 53, 54, 52, 56, 55, 58, 59, 57,
    ];

    /// The sequential show trace of [`DECODE_ORDER`], one row per target as
    /// `(target, from, through, continues, flush)`.
    ///
    /// Hand-derived from the plan's rule with the clip's signalled reorder
    /// bound of 2, which `ffprobe -show_entries stream=has_b_frames` reports
    /// and the codec test `the_reorder_bound_is_the_streams_own` pins. The
    /// count is the reorder rule of HEVC C.5.2.2, and the IDR at each
    /// group's start emits everything waiting, H.264 C.4.4 with
    /// `no_output_of_prior_pics_flag` 0. So the cold first frame needs
    /// decode positions 0 to 2, and each later frame of the group one more
    /// chunk, which is the one chunk per frame of D3. A group's last frame
    /// waits for the next IDR, and when that IDR is handed to the decoder it
    /// emits the whole waiting group, so the group's last two frames are
    /// closed and re-decode from their group start: rows 11, 23, 35 and 47.
    /// The row after a re-decode continues, because the decoder consumed
    /// its own group start with the re-decoded span, S1: rows 12, 24, 36
    /// and 48 queue from one past everything fed. Row 58 is the table's
    /// end, where only the flush emits the last two frames, and row 59
    /// re-decodes after that flush, because a flush makes the decoder
    /// demand a key chunk. A continuation's `from` is one past everything
    /// queued, so row 58's span is empty. Summing the rows' spans, group 0
    /// queues 26 chunks, 3 for its first frame, 1 for each of the next ten
    /// and 13 for its last, each later full group 25, its first frame's
    /// re-decode queued one chunk shorter, and the fifth 23, so 124 chunks
    /// over 6 resets.
    const SEQUENTIAL_PLAN: [(usize, usize, usize, bool, bool); 60] = [
        (0, 0, 2, false, false),
        (1, 3, 3, true, false),
        (2, 4, 4, true, false),
        (3, 5, 5, true, false),
        (4, 6, 6, true, false),
        (5, 7, 7, true, false),
        (6, 8, 8, true, false),
        (7, 9, 9, true, false),
        (8, 10, 10, true, false),
        (9, 11, 11, true, false),
        (10, 12, 12, true, false),
        (11, 0, 12, false, false),
        (12, 13, 14, true, false),
        (13, 15, 15, true, false),
        (14, 16, 16, true, false),
        (15, 17, 17, true, false),
        (16, 18, 18, true, false),
        (17, 19, 19, true, false),
        (18, 20, 20, true, false),
        (19, 21, 21, true, false),
        (20, 22, 22, true, false),
        (21, 23, 23, true, false),
        (22, 24, 24, true, false),
        (23, 12, 24, false, false),
        (24, 25, 26, true, false),
        (25, 27, 27, true, false),
        (26, 28, 28, true, false),
        (27, 29, 29, true, false),
        (28, 30, 30, true, false),
        (29, 31, 31, true, false),
        (30, 32, 32, true, false),
        (31, 33, 33, true, false),
        (32, 34, 34, true, false),
        (33, 35, 35, true, false),
        (34, 36, 36, true, false),
        (35, 24, 36, false, false),
        (36, 37, 38, true, false),
        (37, 39, 39, true, false),
        (38, 40, 40, true, false),
        (39, 41, 41, true, false),
        (40, 42, 42, true, false),
        (41, 43, 43, true, false),
        (42, 44, 44, true, false),
        (43, 45, 45, true, false),
        (44, 46, 46, true, false),
        (45, 47, 47, true, false),
        (46, 48, 48, true, false),
        (47, 36, 48, false, false),
        (48, 49, 50, true, false),
        (49, 51, 51, true, false),
        (50, 52, 52, true, false),
        (51, 53, 53, true, false),
        (52, 54, 54, true, false),
        (53, 55, 55, true, false),
        (54, 56, 56, true, false),
        (55, 57, 57, true, false),
        (56, 58, 58, true, false),
        (57, 59, 59, true, false),
        (58, 60, 59, true, true),
        (59, 48, 59, false, true),
    ];

    /// The presentation index of every decode position, the inverse of
    /// [`DECODE_ORDER`]: decode position `d` carries presentation
    /// `PRESENTATION_OF_DECODE[d]`. The queue stamps each chunk's timestamp
    /// from this map, so an inverted map mislabels every reordered frame.
    const PRESENTATION_OF_DECODE: [usize; 60] = [
        0, 3, 1, 2, 5, 4, 7, 6, 10, 8, 9, 11, 12, 14, 13, 15, 18, 16, 17, 21, 19, 20, 23, 22, 24,
        26, 25, 28, 27, 30, 29, 33, 31, 32, 35, 34, 36, 38, 37, 40, 39, 41, 42, 43, 44, 45, 46, 47,
        48, 51, 49, 50, 54, 52, 53, 56, 55, 59, 57, 58,
    ];

    /// The clip's decode order is the hand-derived table, the random access
    /// points sit at the group boundaries in both orders, and the
    /// presentation times are the container's composition times without the
    /// edit list, 1024 plus 512 per presentation position because the
    /// minimum offset is 1024 and every decode step is 512 ticks.
    #[test]
    fn the_gop12_fixture_decodes_in_its_own_order() {
        let source = opened_gop12(8);
        let table = source.table();
        assert_eq!(table.samples().len(), 60);
        let mut expected_pts = 1024_i64;
        for (sample, expected_decode) in table.samples().iter().zip(DECODE_ORDER) {
            assert_eq!(sample.decode_index, expected_decode);
            assert_eq!(sample.pts, expected_pts);
            expected_pts += 512;
        }
        let rap_presentations: Vec<usize> = table
            .samples()
            .iter()
            .enumerate()
            .filter(|(_, sample)| sample.random_access)
            .map(|(position, _)| position)
            .collect();
        assert_eq!(rap_presentations, [0, 12, 24, 36, 48]);
        let rap_decode_positions: Vec<usize> = table
            .samples()
            .iter()
            .filter(|sample| sample.random_access)
            .map(|sample| sample.decode_index)
            .collect();
        assert_eq!(rap_decode_positions, [0, 12, 24, 36, 48]);
    }

    /// Every decode position names its presentation, so a chunk queued at
    /// decode position `d` is stamped with the sample index that decode
    /// position produces.
    #[test]
    fn every_decode_position_names_its_presentation() {
        let source = opened_gop12(8);
        for (decode_position, expected) in PRESENTATION_OF_DECODE.iter().enumerate() {
            assert_eq!(
                source.presentation_of_decode_index(decode_position),
                Some(*expected),
                "decode position {decode_position}"
            );
        }
        assert_eq!(source.presentation_of_decode_index(60), None);
    }

    /// A cold source plans every target from its own random access point,
    /// the largest multiple of 12 at or before the target's decode position
    /// because the `stss` marks exactly the group-leading IDR pictures.
    /// Hand-derived as row 0 of [`SEQUENTIAL_PLAN`] is: in this clip the
    /// presentations up to `p` of a group occupy its decode positions up to
    /// `p + 1`, so with the reorder bound of 2 the decoder emits `p` once
    /// decode position `p + 2` arrives. A group's last frame waits for the
    /// next group's IDR, 12 past its own start, and the table's last two
    /// frames wait for the flush.
    #[test]
    fn cold_plans_span_from_the_random_access_point() {
        let source = opened_gop12(8);
        assert_eq!(source.reorder_depth, 2);
        for (target, decode_index) in DECODE_ORDER.iter().enumerate() {
            let plan = match source.plan(target) {
                Ok(plan) => plan,
                Err(refusal) => {
                    unreachable!("target {target} is inside the table: {refusal}")
                }
            };
            let group = decode_index - decode_index % 12;
            let (through, flush) = match target {
                58 | 59 => (59, true),
                _ if target % 12 == 11 => (group + 12, false),
                _ => ((target + 2).min(group + 12), false),
            };
            assert!(plan.reset, "target {target}");
            assert_eq!(plan.random_access, group, "target {target}");
            assert_eq!(plan.from_decode_index, group, "target {target}");
            assert_eq!(plan.through_decode_index, through, "target {target}");
            assert_eq!(plan.flush, flush, "target {target}");
        }
    }

    /// Sequential shows follow the hand-derived trace against a decoder
    /// that emits as the WebCodecs state machine and the reorder rules
    /// allow, with the feed state advanced from that decoder's outputs
    /// only, D3. Inside a group each frame queues one chunk. Summing the
    /// rows' spans gives 124 chunks over 6 resets, S1.
    #[test]
    fn sequential_cine_follows_the_hand_derived_trace() {
        let mut source = opened_gop12(8);
        let mut decoder = FakeDecoder::new(2);
        let mut resets = 0;
        let mut chunks = 0;
        for (target, from, through, continues, flush) in SEQUENTIAL_PLAN {
            let plan = match source.plan(target) {
                Ok(plan) => plan,
                Err(refusal) => {
                    unreachable!("target {target} is inside the table: {refusal}")
                }
            };
            assert_eq!(plan.from_decode_index, from, "target {target}");
            assert_eq!(plan.through_decode_index, through, "target {target}");
            assert_eq!(plan.reset, !continues, "target {target}");
            assert_eq!(plan.flush, flush, "target {target}");
            if plan.reset {
                resets += 1;
            }
            chunks += plan.span().count();
            let emitted = show_with(&mut source, &mut decoder, plan);
            assert!(emitted.contains(&target), "target {target} was emitted");
        }
        assert_eq!(resets, 6);
        assert_eq!(chunks, 124);
        assert_eq!(decoder.decoded, 124, "the decoder saw every chunk once");
    }

    /// The ruling's regression, Q2: a decoder whose output window is 4
    /// against the model's 2 never outputs the target within the span, so
    /// the backstop flushes and settles every show. Each flush emitted its
    /// target, so the depth rises, R11, and once the model reaches the
    /// window the shows resolve from the decoder's own outputs, so the
    /// backstop fires on the first two shows only. The frames the flush
    /// emitted before a later target are closed, so those shows re-decode,
    /// which is the needless reset Q3 accepts.
    #[test]
    fn a_window_four_decoder_settles_every_show_against_a_model_of_two() {
        let mut source = opened_gop12(8);
        let mut decoder = FakeDecoder::new(4);
        let mut backstops = 0;
        for target in 0..60_usize {
            let plan = match source.plan(target) {
                Ok(plan) => plan,
                Err(refusal) => unreachable!("target {target} is inside the table: {refusal}"),
            };
            let (emitted, fired) = driven_show(&mut source, &mut decoder, target, plan);
            assert!(emitted.contains(&target), "target {target} was emitted");
            backstops += usize::from(fired);
        }
        assert_eq!(backstops, 2);
        assert_eq!(source.reorder_depth, 4, "each flush raised the depth");
    }

    /// The other regression, Q2: a decoder whose window is 2 against a
    /// model of 4 outputs the target long before the model's span ends, so
    /// the backstop never fires and no show is flushed by it. The deeper
    /// model's early emissions are absorbed by the fed-through continue,
    /// so the resets are the trace's own rows plus the table's last
    /// three, and they stay within the model 2 count, the sequential
    /// trace's 6, plus one per group start, R11.
    #[test]
    fn a_window_two_decoder_is_never_flushed_against_a_model_of_four() {
        let mut source = opened_gop12(8);
        source.raise_reorder_depth();
        source.raise_reorder_depth();
        assert_eq!(source.reorder_depth, 4);
        let mut decoder = FakeDecoder::new(2);
        let mut backstops = 0;
        let mut resets = 0;
        for target in 0..60_usize {
            let plan = match source.plan(target) {
                Ok(plan) => plan,
                Err(refusal) => unreachable!("target {target} is inside the table: {refusal}"),
            };
            resets += usize::from(plan.reset);
            let (emitted, fired) = driven_show(&mut source, &mut decoder, target, plan);
            assert!(emitted.contains(&target), "target {target} was emitted");
            backstops += usize::from(fired);
        }
        assert_eq!(backstops, 0);
        assert!(resets <= 6 + 5, "resets {resets} over the group bound");
    }

    /// A ceiling flush whose queue never drained raises no depth, R17: the
    /// flush of a busy queue had another cause, and says nothing about the
    /// decoder's output window. The fake is slowed to one chunk every
    /// second tick, so the thirteen chunk span of a cold show of
    /// presentation 10 keeps the queue busy past the sixteen tick ceiling,
    /// and the flush emits the target with the depth unchanged.
    #[test]
    fn a_ceiling_flush_on_a_busy_queue_leaves_the_depth_unchanged() {
        let mut source = opened_gop12(8);
        let mut decoder = FakeDecoder::new(2);
        decoder.slow = 2;
        let depth_before = source.reorder_depth;
        let plan = match source.plan(10) {
            Ok(plan) => plan,
            Err(refusal) => unreachable!("target 10 is inside the table: {refusal}"),
        };
        assert_eq!(plan.through_decode_index, 12, "the cold span is 13 chunks");
        let (emitted, fired) = driven_show(&mut source, &mut decoder, 10, plan);
        assert!(fired, "the ceiling flushed the busy queue");
        assert!(emitted.contains(&10), "the flush emitted the target");
        assert_eq!(
            source.reorder_depth, depth_before,
            "no raise follows a flush of a queue that never drained"
        );
    }

    /// An H.264 IDR with no_output_of_prior_pics_flag 1 discards the
    /// pictures the model emits, C.4.4. Until the stream's own flag
    /// reaches the plan, the show of presentation 10, which the IDR at
    /// decode position 12 was to emit, stalls to the backstop, whose
    /// flush gives it nothing: the show settles with the no-output
    /// refusal and, the flush having emitted no target, the depth is
    /// unchanged, R11.
    #[test]
    fn an_idr_that_discards_waiting_pictures_settles_by_the_backstop() {
        let mut source = opened_gop12(8);
        let mut decoder = FakeDecoder::new(2);
        for (target, _, through, continues, flush) in SEQUENTIAL_PLAN.iter().take(10) {
            let plan = match source.plan(*target) {
                Ok(plan) => plan,
                Err(refusal) => {
                    unreachable!("target {target} is inside the table: {refusal}")
                }
            };
            assert_eq!(plan.through_decode_index, *through, "target {target}");
            assert_eq!(plan.reset, !continues, "target {target}");
            assert_eq!(plan.flush, *flush, "target {target}");
            let emitted = show_with(&mut source, &mut decoder, plan);
            assert!(emitted.contains(target), "target {target} was emitted");
        }
        // The IDR at decode position 12 carries presentation 12, so the
        // flag is planted there: its pictures waiting before it are
        // discarded, not output, C.4.4 with the flag 1.
        decoder.discard_waiting_at = Some(12);
        let plan = match source.plan(10) {
            Ok(plan) => plan,
            Err(refusal) => unreachable!("target 10 is inside the table: {refusal}"),
        };
        let (emitted, fired) = driven_show(&mut source, &mut decoder, 10, plan);
        assert!(fired, "the backstop flushed the stalled show");
        assert!(!emitted.contains(&10), "the discarded frame never came");
        assert_eq!(
            source.reorder_depth, 2,
            "a flush that emitted no target raises nothing, R11"
        );
    }

    /// h264_flag1.h264, the flag 1 fixture crafted by `craft_flag1.py`,
    /// whose second group's IDR carries `no_output_of_prior_pics_flag` 1,
    /// C.4.4.
    fn flag1_stream() -> Vec<u8> {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../ocelli-codec/tests/fixtures/video/h264_flag1.h264");
        let read = std::fs::read(path);
        assert!(read.is_ok(), "the shared demux fixture is readable");
        read.unwrap_or_default()
    }

    /// h264_flag1_signal4.h264, the same pictures with a VUI bitstream
    /// restriction signalling max_num_reorder_frames 4.
    fn flag1_signalled_stream() -> Vec<u8> {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../ocelli-codec/tests/fixtures/video/h264_flag1_signal4.h264");
        let read = std::fs::read(path);
        assert!(read.is_ok(), "the shared demux fixture is readable");
        read.unwrap_or_default()
    }

    /// h264_flag1_norepeat.mp4, the flag 1 pictures whose parameter sets
    /// ride the first IDR sample's own only, so the later start samples
    /// carry none in band and the avc3 record carries none either, R20.
    fn flag1_norepeat_stream() -> Vec<u8> {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../ocelli-codec/tests/fixtures/video/h264_flag1_norepeat.mp4");
        let read = std::fs::read(path);
        assert!(read.is_ok(), "the shared demux fixture is readable");
        read.unwrap_or_default()
    }

    /// The flag 1 fixture: three groups of four 64 by 64 pictures, the
    /// decode order IDR, P, B, B per group, so the table reorders by one.
    /// The second group's IDR carries the flag 1, C.4.4, so the plan ends
    /// the span before it with the flush that outputs the waiting frames.
    /// Every frame is shown on the first pass, no backstop fires, and the
    /// depth is unchanged, R11. The decoder honours the flag: whatever
    /// still waits when that IDR decodes is discarded, planted at its
    /// presentation index 4.
    #[test]
    fn a_flag_1_idr_outputs_its_waiting_on_the_first_pass() {
        let mut source = match VideoSource::open(flag1_stream(), H264_HIGH_41, 8) {
            Ok(source) => source,
            Err(refusal) => unreachable!("the flag 1 fixture opens: {refusal}"),
        };
        assert_eq!(source.reorder_depth, 1, "the table's own measured depth");
        let mut decoder = FakeDecoder::new(1);
        decoder.discard_waiting_at = Some(4);
        for target in 0..12_usize {
            let plan = match source.plan(target) {
                Ok(plan) => plan,
                Err(refusal) => unreachable!("target {target} is inside the table: {refusal}"),
            };
            let (emitted, fired) = driven_show(&mut source, &mut decoder, target, plan);
            assert!(!fired, "target {target} needed no backstop");
            assert!(emitted.contains(&target), "target {target} was emitted");
        }
        assert_eq!(source.reorder_depth, 1, "the depth is unchanged");
    }

    /// The signalled bound fixture, whose VUI bitstream restriction names
    /// max_num_reorder_frames 4 while the table reorders by one: the
    /// starting depth is the signalled bound, R11's raise, and not the
    /// measured depth and not the inference of E.2.1, which a stream that
    /// signals no bound does not get.
    #[test]
    fn the_starting_depth_raises_to_the_signalled_bound() {
        let source = match VideoSource::open(flag1_signalled_stream(), H264_HIGH_41, 8) {
            Ok(source) => source,
            Err(refusal) => unreachable!("the signalled bound fixture opens: {refusal}"),
        };
        assert_eq!(source.reorder_depth, 4);
    }

    /// The depth never passes MAX_DPB_FRAMES, R11's cap: twenty raises on
    /// the gop12 source stop at the cap.
    #[test]
    fn the_depth_never_passes_the_dpb_cap() {
        let mut source = opened_gop12(8);
        for _ in 0..20 {
            source.raise_reorder_depth();
        }
        assert_eq!(source.reorder_depth, 16);
    }

    /// A second show of a frame the decoder already emitted re-decodes the
    /// span from the group start, because its output was closed, and the
    /// emitted position comes from the decoder's outputs, never from what
    /// was queued, D3.
    #[test]
    fn a_second_show_of_an_emitted_frame_replans_from_the_group_start() {
        let mut source = opened_gop12(8);
        let mut decoder = FakeDecoder::new(2);
        for target in 0..=2 {
            let plan = match source.plan(target) {
                Ok(plan) => plan,
                Err(refusal) => {
                    unreachable!("target {target} is inside the table: {refusal}")
                }
            };
            let _emitted = show_with(&mut source, &mut decoder, plan);
        }
        // Presentation 3 is queued, decode position 1, and not emitted, so
        // it continues with nothing new to queue for its own frame.
        let plan = match source.plan(3) {
            Ok(plan) => plan,
            Err(refusal) => unreachable!("target 3 is inside the table: {refusal}"),
        };
        assert!(!plan.reset, "a queued frame not yet emitted continues");
        // Presentation 2 was emitted, so it re-decodes.
        let plan = match source.plan(2) {
            Ok(plan) => plan,
            Err(refusal) => unreachable!("target 2 is inside the table: {refusal}"),
        };
        assert_eq!(
            plan,
            super::Plan {
                random_access: 0,
                from_decode_index: 0,
                through_decode_index: 4,
                reset: true,
                flush: false,
            }
        );
    }

    /// A target outside the table is refused, a still-image syntax is not a
    /// video syntax, and the MPEG-2 answer follows the seam the feature
    /// decides: the plain video build refuses the source with code 3 and a
    /// message that names the MPEG-2 module, while the mpeg2 build opens the
    /// session and `decode_rust` produces the visible I420 crop, the plan's
    /// AC5.
    #[test]
    fn refusals_name_their_reasons() {
        assert!(matches!(
            VideoSource::open(gop12_stream(), JPEG_BASELINE, 8),
            Err(VideoRefusal::NotVideoTransferSyntax)
        ));
        #[cfg(not(feature = "mpeg2-worker"))]
        {
            let refusal = match VideoSource::open(mpeg2_stream(), MPEG2_MP_ML, 8) {
                Ok(_) => unreachable!("MPEG-2 is refused before any decode"),
                Err(refusal) => refusal,
            };
            assert_eq!(refusal, VideoRefusal::Mpeg2);
            assert_eq!(
                refusal.code(),
                3,
                "the shell's code table names MPEG-2 as 3"
            );
            assert!(
                refusal
                    .to_string()
                    .contains("reopen the stream with the MPEG-2 module"),
                "{}",
                refusal
            );
        }
        #[cfg(feature = "mpeg2-worker")]
        {
            let mut source = match VideoSource::open(mpeg2_stream(), MPEG2_MP_ML, 8) {
                Ok(source) => source,
                Err(refusal) => unreachable!("the mpeg2 build opens the fixture: {refusal}"),
            };
            let config = source.table().codec_config();
            let columns = usize::try_from(config.visible_size.width).unwrap_or(0);
            let rows = usize::try_from(config.visible_size.height).unwrap_or(0);
            let mut planes = Vec::new();
            match source.decode_rust(0, &mut planes) {
                Ok(()) => {}
                Err(refusal) => unreachable!("the session decoded the first sample: {refusal}"),
            }
            assert_eq!(
                planes.len(),
                columns * rows * 3 / 2,
                "the tight visible I420 crop"
            );
            assert_eq!(
                planes.first().copied(),
                Some(MPEG2_SAMPLE0_Y),
                "the fixture's known luma at sample 0"
            );
        }
        let source = opened_gop12(8);
        assert_eq!(source.plan(60), Err(VideoRefusal::OutOfRange));
        assert_eq!(source.plan(usize::MAX), Err(VideoRefusal::OutOfRange));
    }

    /// The shell's MPEG-2 UID list in `packages/core/src/video.ts` and the
    /// codec registry's MPEG-2 set name the same four transfer syntaxes.
    /// The list routes an MPEG-2 stream to the MPEG-2 module before any
    /// byte moves, so a Rust arm that gains or loses a UID while the shell
    /// list stands still sends that stream to the wrong module. This test
    /// is `#[cfg(feature = "mpeg2-worker")]` and runs in the mpeg2-worker
    /// build, which `bin/ocelli.sh`'s test gate arm runs beside the
    /// video-worker suite, so a manual run is never the only check.
    #[test]
    #[cfg(feature = "mpeg2-worker")]
    fn the_shell_mpeg2_uid_list_matches_the_codec_registry() {
        use ocelli_codec::video::codec_for_transfer_syntax;
        let ts = include_str!("../../../packages/core/src/video.ts");
        // The constant's own lines, from its declaration to its closing
        // bracket, read line by line so no slice of the file is taken. One
        // UID sits between a pair of quotes per line, so the text before
        // the closing quote is the UID itself.
        let mut shell = Vec::new();
        let mut inside = false;
        for line in ts.lines() {
            if !inside {
                inside = line.contains("VIDEO_MPEG2_TRANSFER_SYNTAX_UIDS");
                continue;
            }
            if line.starts_with(']') {
                break;
            }
            if let Some(uid) = line
                .trim_start()
                .strip_prefix('"')
                .and_then(|rest| rest.split('"').next())
            {
                shell.push(uid.to_string());
            }
        }
        let registry: Vec<String> = ocelli_codec::KNOWN_TRANSFER_SYNTAXES
            .iter()
            .filter(|uid| codec_for_transfer_syntax(uid) == Some(VideoCodec::Mpeg2))
            .map(|uid| (*uid).to_string())
            .collect();
        assert_eq!(
            shell, registry,
            "the shell list and the registry's MPEG-2 set"
        );
    }

    /// A session with the video open's stack of `samples` keys installed,
    /// the shape every landing test runs against.
    #[cfg(feature = "mpeg2-worker")]
    fn mpeg2_landing_session(samples: usize) -> (crate::session::Session, u32) {
        let viewport = match ocelli_viewport::commands::StackViewport::try_identity(7) {
            Ok(viewport) => viewport,
            Err(_) => unreachable!("the identity chain is in domain"),
        };
        let mut session = crate::session::Session::new(viewport);
        let epoch = match configure_stack_of(&mut session, samples) {
            Ok(epoch) => epoch,
            Err(refusal) => unreachable!("the stack installs: {refusal}"),
        };
        (session, epoch)
    }

    /// Scroll the viewport from `from` to `to`, the command the held-frame
    /// test drives, so `commit_selected_frame` accepts a target the
    /// selection names.
    #[cfg(feature = "mpeg2-worker")]
    fn scroll_selection(session: &mut crate::session::Session, from: usize, to: usize) {
        let step = i32::try_from(to as i64 - from as i64).unwrap_or(0);
        let mut command = Vec::new();
        command.extend_from_slice(&11_u16.to_le_bytes());
        command.extend_from_slice(&session.viewport().id().to_le_bytes());
        command.extend_from_slice(&4_u32.to_le_bytes());
        command.extend_from_slice(&step.to_le_bytes());
        let len = u32::try_from(command.len()).unwrap_or(0);
        let address = session.alloc(len);
        let ticket = session.bulk_ticket();
        let Some(slot) = session.bulk_mut(address) else {
            unreachable!("the command slot is free");
        };
        slot.copy_from_slice(&command);
        assert_eq!(session.apply_commands(ticket, len), 1);
    }

    /// Decode presentation sample `index` with the Rust session and land
    /// its planes under that index, the glue's synchronous branch's own
    /// two steps.
    #[cfg(feature = "mpeg2-worker")]
    fn decode_and_land(
        source: &mut VideoSource,
        session: &mut crate::session::Session,
        buffers: &mut Buffers,
        index: usize,
        epoch: u32,
    ) -> Result<(), VideoRefusal> {
        let config = source.table().codec_config();
        let columns = config.visible_size.width;
        let rows = config.visible_size.height;
        source.decode_rust(index, &mut buffers.planes)?;
        let landing = Landing {
            format: PlaneFormat::I420,
            columns: usize::try_from(columns).unwrap_or(0),
            rows: usize::try_from(rows).unwrap_or(0),
            size: u32::try_from(buffers.planes.len()).unwrap_or(0),
            target: index,
            epoch,
        };
        super::land_planes(session, source, buffers, landing)
    }

    /// The bits of the committed frame, the bytes a later commit of the
    /// same sample must reproduce.
    #[cfg(feature = "mpeg2-worker")]
    fn committed_bits(session: &crate::session::Session) -> Vec<u32> {
        session
            .stored_samples()
            .iter()
            .map(|s| s.0.to_bits())
            .collect()
    }

    /// The mpeg2 build opens the fixture, `decode_rust` fills the tight
    /// I420 crop, and `land_planes` commits the sample index the session
    /// decoded, 1b steps 5 and 6. The session holds the stream, so the
    /// source has dropped its own copy and no sample bytes remain to feed
    /// a WebCodecs queue.
    #[test]
    #[cfg(feature = "mpeg2-worker")]
    fn an_mpeg2_source_decodes_and_commits_the_sample_index_it_decoded() {
        let mut source = match VideoSource::open(mpeg2_stream(), MPEG2_MP_ML, 8) {
            Ok(source) => source,
            Err(refusal) => unreachable!("the mpeg2 build opens the fixture: {refusal}"),
        };
        assert!(
            source.sample_bytes(0).is_none(),
            "the session holds the stream, so the source dropped its copy"
        );
        let samples = source.table().samples().len();
        let (mut session, epoch) = mpeg2_landing_session(samples);
        let config = source.table().codec_config();
        let columns = config.visible_size.width;
        let rows = config.visible_size.height;
        let mut buffers = Buffers::default();
        source
            .decode_rust(0, &mut buffers.planes)
            .unwrap_or_else(|refusal| {
                unreachable!("the session decoded the first sample: {refusal}")
            });
        assert_eq!(
            buffers.planes.len(),
            columns as usize * rows as usize * 3 / 2,
            "the tight visible I420 crop"
        );
        assert_eq!(
            buffers.planes.first().copied(),
            Some(MPEG2_SAMPLE0_Y),
            "the fixture's known luma at sample 0"
        );
        let landing = Landing {
            format: PlaneFormat::I420,
            columns: usize::try_from(columns).unwrap_or(0),
            rows: usize::try_from(rows).unwrap_or(0),
            size: u32::try_from(buffers.planes.len()).unwrap_or(0),
            target: 0,
            epoch,
        };
        assert_eq!(
            super::land_planes(&mut session, &source, &mut buffers, landing),
            Ok(())
        );
        assert!(
            session.has_committed_video_frame(0, epoch),
            "the sample index the session decoded is the committed one"
        );
        assert!(!session.has_committed_video_frame(1, epoch));
        let meta = session
            .last_meta()
            .unwrap_or_else(|| unreachable!("the commit wrote its meta"));
        assert_eq!(meta.columns, columns);
        assert_eq!(meta.rows, rows);
        // The next show of the next sample commits under its own index.
        scroll_selection(&mut session, 0, 1);
        assert_eq!(
            decode_and_land(&mut source, &mut session, &mut buffers, 1, epoch),
            Ok(())
        );
        assert!(session.has_committed_video_frame(1, epoch));
    }

    /// The session's own rule, that a sample's frame is the same whatever
    /// order the samples are asked for in, holds through the commit: a
    /// shuffled request order commits the same bytes per sample index, the
    /// plan's 7e list.
    #[test]
    #[cfg(feature = "mpeg2-worker")]
    fn a_shuffled_request_order_commits_the_same_bytes() {
        let samples = {
            let source = match VideoSource::open(mpeg2_stream(), MPEG2_MP_ML, 8) {
                Ok(source) => source,
                Err(refusal) => unreachable!("the mpeg2 build opens the fixture: {refusal}"),
            };
            source.table().samples().len()
        };
        assert_eq!(
            samples, 12,
            "the fixture's own frame count the shuffle names"
        );
        let mut sequential = Vec::new();
        let (mut session, epoch) = mpeg2_landing_session(samples);
        let mut source = match VideoSource::open(mpeg2_stream(), MPEG2_MP_ML, 8) {
            Ok(source) => source,
            Err(refusal) => unreachable!("the mpeg2 build opens the fixture: {refusal}"),
        };
        let mut buffers = Buffers::default();
        let mut current = 0_usize;
        for index in 0..samples {
            scroll_selection(&mut session, current, index);
            current = index;
            assert_eq!(
                decode_and_land(&mut source, &mut session, &mut buffers, index, epoch),
                Ok(())
            );
            sequential.push((index, committed_bits(&session)));
        }
        // One shuffled order over the same table, each sample decoded
        // wherever its request falls in the run.
        let shuffled = [7, 0, 11, 3, 5, 1, 9, 2, 8, 4, 10, 6];
        let (mut session, epoch) = mpeg2_landing_session(samples);
        let mut source = match VideoSource::open(mpeg2_stream(), MPEG2_MP_ML, 8) {
            Ok(source) => source,
            Err(refusal) => unreachable!("the mpeg2 build opens the fixture: {refusal}"),
        };
        let mut buffers = Buffers::default();
        let mut current = 0_usize;
        for index in shuffled {
            scroll_selection(&mut session, current, index);
            current = index;
            assert_eq!(
                decode_and_land(&mut source, &mut session, &mut buffers, index, epoch),
                Ok(())
            );
            let expected = &sequential
                .iter()
                .find(|(sequential_index, _)| *sequential_index == index)
                .unwrap_or_else(|| unreachable!("every shuffled index is in the table"))
                .1;
            assert_eq!(
                committed_bits(&session),
                *expected,
                "sample {index} committed the same bytes in the shuffled order"
            );
        }
    }

    /// Every sample decodes and lands in a shuffled order, and each
    /// committed index carries that index's own picture in presentation
    /// order, review pass 2 S1. The fixture has B-frames, so decode order
    /// and presentation order differ, and the expected bytes are the
    /// session's own `decode_to` of the same index, decoded in
    /// presentation order on a reference session of the same stream.
    #[test]
    #[cfg(feature = "mpeg2-worker")]
    fn a_shuffled_show_order_lands_each_index_its_own_presentation_picture() {
        use super::{Frame, Mpeg2Session, visible_i420};
        let stream = mpeg2_stream();
        let table = match demux(&stream, VideoCodec::Mpeg2) {
            Ok(table) => table,
            Err(error) => unreachable!("the fixture demuxes: {error}"),
        };
        let samples = table.samples().len();
        let config = table.codec_config();
        let columns = config.visible_size.width;
        let rows = config.visible_size.height;
        // The reference: the session's own decode_to of each index, in
        // presentation order, cropped the way decode_rust crops.
        let mut reference = match Mpeg2Session::open(&table, &stream) {
            Ok(session) => session,
            Err(error) => unreachable!("the session opens: {error}"),
        };
        let mut frame = Frame {
            width: 0,
            height: 0,
            y: Vec::new(),
            cb: Vec::new(),
            cr: Vec::new(),
        };
        let mut expected = Vec::new();
        for index in 0..samples {
            match reference.decode_to(index, &mut frame) {
                Ok(()) => {}
                Err(error) => unreachable!("the reference decoded {index}: {error}"),
            }
            let mut crop = Vec::new();
            match visible_i420(&frame, columns, rows, &mut crop) {
                Ok(()) => {}
                Err(error) => unreachable!("the reference cropped {index}: {error}"),
            }
            expected.push(crop);
        }
        // The shuffled run through the wasm path's own two steps, each
        // sample decoded wherever its request falls in the run and landed
        // under its own index.
        let shuffled = [7, 0, 11, 3, 5, 1, 9, 2, 8, 4, 10, 6];
        let (mut session, epoch) = mpeg2_landing_session(samples);
        let mut source = match VideoSource::open(stream, MPEG2_MP_ML, 8) {
            Ok(source) => source,
            Err(refusal) => unreachable!("the mpeg2 build opens the fixture: {refusal}"),
        };
        let mut buffers = Buffers::default();
        let mut current = 0_usize;
        for index in shuffled {
            scroll_selection(&mut session, current, index);
            current = index;
            match source.decode_rust(index, &mut buffers.planes) {
                Ok(()) => {}
                Err(refusal) => unreachable!("the session decoded {index}: {refusal}"),
            }
            assert_eq!(
                buffers.planes,
                *expected
                    .get(index)
                    .unwrap_or_else(|| unreachable!("every shuffled index is in the table")),
                "sample {index} decoded its own picture in presentation order"
            );
            let landing = Landing {
                format: PlaneFormat::I420,
                columns: usize::try_from(columns).unwrap_or(0),
                rows: usize::try_from(rows).unwrap_or(0),
                size: u32::try_from(buffers.planes.len()).unwrap_or(0),
                target: index,
                epoch,
            };
            assert_eq!(
                super::land_planes(&mut session, &source, &mut buffers, landing),
                Ok(())
            );
            let index = u32::try_from(index).unwrap_or(u32::MAX);
            assert!(
                session.has_committed_video_frame(index, epoch),
                "sample {index} committed under its own index"
            );
        }
    }

    /// A decode the session refuses commits nothing: the shown frame stays
    /// the committed one, with its own bytes, the plan's 7e list.
    #[test]
    #[cfg(feature = "mpeg2-worker")]
    fn a_refused_mpeg2_decode_commits_nothing_and_keeps_the_shown_frame() {
        let mut source = match VideoSource::open(mpeg2_stream(), MPEG2_MP_ML, 8) {
            Ok(source) => source,
            Err(refusal) => unreachable!("the mpeg2 build opens the fixture: {refusal}"),
        };
        let samples = source.table().samples().len();
        let (mut session, epoch) = mpeg2_landing_session(samples);
        let mut buffers = Buffers::default();
        assert_eq!(
            decode_and_land(&mut source, &mut session, &mut buffers, 0, epoch),
            Ok(())
        );
        let shown = committed_bits(&session);
        // A sample past the table is refused by name, and the refusal
        // carries no input bytes.
        let refusal = match source.decode_rust(samples, &mut buffers.planes) {
            Ok(()) => unreachable!("a sample past the table is refused"),
            Err(refusal) => refusal,
        };
        // A sample past the table is refused by name, and the refusal
        // carries no input bytes. The exact structure name the session
        // gives is pinned, review pass 2 S3: a refactor that drops the
        // session's own name for a meaningless one is a failure here, so
        // a mis-authored stream always refuses with its reason in the
        // browser.
        assert_eq!(
            refusal,
            VideoRefusal::Mpeg2("MPEG-2 session"),
            "the session's own past-the-table refusal, by name: {refusal}"
        );
        assert_eq!(refusal.code(), 3);
        assert_eq!(
            committed_bits(&session),
            shown,
            "the refused decode committed nothing"
        );
        assert!(
            session.has_committed_video_frame(0, epoch),
            "the shown frame is still the committed one"
        );
    }

    /// The gop4 stream's declared MONOCHROME2 row, slice D: one sample per
    /// pixel under the MPEG-2 syntax, everything else agreeing with the
    /// stream so the disagreement records stay quiet and the photometric
    /// is the only thing this open changes.
    #[cfg(feature = "mpeg2-worker")]
    fn monochrome2_declarations() -> VideoInstanceDeclarations {
        VideoInstanceDeclarations {
            rows: 64,
            columns: 64,
            number_of_frames: 12,
            planar_configuration: None,
            bits_allocated: 8,
            samples_per_pixel: 1,
        }
    }

    /// The same row with the colour declaration, the control the photometric
    /// test reads.
    #[cfg(feature = "mpeg2-worker")]
    fn colour_declarations() -> VideoInstanceDeclarations {
        VideoInstanceDeclarations {
            rows: 64,
            columns: 64,
            number_of_frames: 12,
            planar_configuration: Some(0),
            bits_allocated: 8,
            samples_per_pixel: 3,
        }
    }

    /// A MONOCHROME2 open commits one exact `f32` per stored Y byte, each
    /// equal to the colour file's own Y plane the session's `decode_to`
    /// crops, slice D. The hand check: the frame's studio-black pixels
    /// stay stored value 16, there being no YBR transform and no range
    /// expansion, and the fixture's known first luma stays 78.
    #[test]
    #[cfg(feature = "mpeg2-worker")]
    fn a_monochrome2_open_commits_the_colour_file_s_own_y_plane() {
        use super::{Frame, Mpeg2Session, visible_i420};
        let stream = mpeg2_stream();
        let mut source = match VideoSource::open_with_declarations(
            stream.clone(),
            MPEG2_MP_ML,
            8,
            Some(monochrome2_declarations()),
        ) {
            Ok(source) => source,
            Err(refusal) => unreachable!("the mono open admits one sample per pixel: {refusal}"),
        };
        assert!(source.monochrome2(), "the one-sample MPEG-2 open is mono");
        let samples = source.table().samples().len();
        let (mut session, epoch) = mpeg2_landing_session(samples);
        let mut buffers = Buffers::default();
        assert_eq!(
            decode_and_land(&mut source, &mut session, &mut buffers, 0, epoch),
            Ok(())
        );
        // The reference: the session's own decode_to of the same index,
        // cropped the way decode_rust crops, whose Y plane is the colour
        // file's own.
        let table = match demux(&stream, VideoCodec::Mpeg2) {
            Ok(table) => table,
            Err(error) => unreachable!("the fixture demuxes: {error}"),
        };
        let config = table.codec_config();
        let columns = usize::try_from(config.visible_size.width).unwrap_or(0);
        let rows = usize::try_from(config.visible_size.height).unwrap_or(0);
        let mut reference_session = match Mpeg2Session::open(&table, &stream) {
            Ok(session) => session,
            Err(error) => unreachable!("the reference session opens: {error}"),
        };
        let mut frame = Frame {
            width: 0,
            height: 0,
            y: Vec::new(),
            cb: Vec::new(),
            cr: Vec::new(),
        };
        match reference_session.decode_to(0, &mut frame) {
            Ok(()) => {}
            Err(error) => unreachable!("the reference decoded 0: {error}"),
        }
        let mut crop = Vec::new();
        match visible_i420(
            &frame,
            config.visible_size.width,
            config.visible_size.height,
            &mut crop,
        ) {
            Ok(()) => {}
            Err(error) => unreachable!("the reference cropped 0: {error}"),
        }
        // The commit is one f32 per pixel, each the stored Y exactly,
        // compared through the bits the exact `u8` to `f32` map produces.
        let pixels = columns * rows;
        let committed = committed_bits(&session);
        assert_eq!(
            committed.len(),
            pixels,
            "one sample per pixel, not the converted triple"
        );
        let expected: Vec<u32> = crop
            .iter()
            .take(pixels)
            .map(|byte| f32::from(*byte).to_bits())
            .collect();
        assert_eq!(
            committed, expected,
            "every pixel committed the colour file's own stored Y exactly"
        );
        // The hand check, by name: the frame's studio-black pixels commit
        // stored value 16, there being no YBR transform and no range
        // expansion, and the fixture's known first luma stays its own
        // stored value.
        let black = crop
            .iter()
            .take(pixels)
            .zip(committed.iter())
            .filter(|(byte, _)| **byte == 16)
            .map(|(_, bits)| *bits)
            .collect::<Vec<_>>();
        assert!(
            !black.is_empty(),
            "the fixture's own frame carries studio black to hand check"
        );
        assert_eq!(
            black,
            vec![16.0_f32.to_bits(); black.len()],
            "studio black stays stored value 16"
        );
        let first = crop.first().copied().unwrap_or(0);
        assert_eq!(
            committed.first().copied(),
            Some(f32::from(first).to_bits()),
            "the fixture's known first luma commits its own stored value"
        );
    }

    /// A MONOCHROME2 commit draws through the session's monochrome CPU
    /// route, slice D: the converted route refuses a one-sample payload,
    /// so the draw succeeding is the route itself, and the window decides
    /// the display.
    #[test]
    #[cfg(feature = "mpeg2-worker")]
    fn a_monochrome2_commit_draws_through_the_monochrome_route() {
        let mut source = match VideoSource::open_with_declarations(
            mpeg2_stream(),
            MPEG2_MP_ML,
            8,
            Some(monochrome2_declarations()),
        ) {
            Ok(source) => source,
            Err(refusal) => unreachable!("the mono open admits one sample per pixel: {refusal}"),
        };
        let samples = source.table().samples().len();
        let (mut session, epoch) = mpeg2_landing_session(samples);
        let mut buffers = Buffers::default();
        assert_eq!(
            decode_and_land(&mut source, &mut session, &mut buffers, 0, epoch),
            Ok(())
        );
        assert!(
            session.bind_cpu(64.0, 64.0, 1.0).is_ok(),
            "the CPU raster binds"
        );
        assert!(
            session.draw_committed_video().is_ok(),
            "the one-sample commit draws, which only the mono route accepts"
        );
        assert!(
            session.draw_settled_committed().is_ok(),
            "the remembered shade redraws the same route"
        );
    }

    /// The metadata names the photometric, slice D: a one-sample MPEG-2
    /// instance is MONOCHROME2, and a raw open, which carries no
    /// declarations, and a colour instance stay YBR_PARTIAL_420.
    #[test]
    #[cfg(feature = "mpeg2-worker")]
    fn metadata_names_the_photometric() {
        let mono = match VideoSource::open_with_declarations(
            mpeg2_stream(),
            MPEG2_MP_ML,
            8,
            Some(monochrome2_declarations()),
        ) {
            Ok(source) => source,
            Err(refusal) => unreachable!("the mono open admits one sample per pixel: {refusal}"),
        };
        let raw = match VideoSource::open(mpeg2_stream(), MPEG2_MP_ML, 8) {
            Ok(source) => source,
            Err(refusal) => unreachable!("the raw open: {refusal}"),
        };
        let colour = match VideoSource::open_with_declarations(
            mpeg2_stream(),
            MPEG2_MP_ML,
            8,
            Some(colour_declarations()),
        ) {
            Ok(source) => source,
            Err(refusal) => unreachable!("the colour open: {refusal}"),
        };
        let mono = String::from_utf8(mono.metadata_json()).unwrap_or_default();
        let raw = String::from_utf8(raw.metadata_json()).unwrap_or_default();
        let colour = String::from_utf8(colour.metadata_json()).unwrap_or_default();
        assert!(
            mono.contains("\"photometric\":\"MONOCHROME2\""),
            "the mono instance names MONOCHROME2: {mono}"
        );
        assert!(
            raw.contains("\"photometric\":\"YBR_PARTIAL_420\""),
            "the raw open stays YBR_PARTIAL_420: {raw}"
        );
        assert!(
            colour.contains("\"photometric\":\"YBR_PARTIAL_420\""),
            "the colour instance stays YBR_PARTIAL_420: {colour}"
        );
    }

    /// The held-frame predicate holds for the shown MONOCHROME2 index,
    /// slice D. The decision itself lives only in the wasm32 glue:
    /// `video_glue` compiles for wasm32 alone, and its private async
    /// `show` asks [`held_frame_committed`] before it decodes, so no
    /// host-callable function both decides on the held frame and decodes,
    /// and neither the source nor the session carries a decode counter a
    /// test could read. The test drives the two host-callable steps the
    /// glue's Rust branch runs, `decode_to` and the luma landing's
    /// commit, over the real fixture and a real commit, and asserts the
    /// exact predicate the glue asks for the shown index, against a
    /// sample whose frame was never committed, and with no shown index
    /// at all, the shape the glue asks before any show. It counts no
    /// decodes and its name claims none.
    #[test]
    #[cfg(feature = "mpeg2-worker")]
    fn a_monochrome2_shown_index_answers_the_held_frame_predicate() {
        let mut source = match VideoSource::open_with_declarations(
            mpeg2_stream(),
            MPEG2_MP_ML,
            8,
            Some(monochrome2_declarations()),
        ) {
            Ok(source) => source,
            Err(refusal) => unreachable!("the mono open admits one sample per pixel: {refusal}"),
        };
        let samples = source.table().samples().len();
        let (mut session, epoch) = mpeg2_landing_session(samples);
        let mut buffers = Buffers::default();
        assert_eq!(
            decode_and_land(&mut source, &mut session, &mut buffers, 0, epoch),
            Ok(())
        );
        // The exact predicate the glue's show asks at its held-frame
        // shortcut: the shown index, the accepted epoch, and the
        // selection still on the shown sample.
        assert!(
            super::held_frame_committed(&session, Some(0), 0, epoch),
            "the shown mono index answers the held-frame predicate"
        );
        assert!(
            !super::held_frame_committed(&session, Some(1), 1, epoch),
            "a sample with no committed frame misses the held-frame predicate"
        );
        // The glue asks the same predicate with no shown index before any
        // show, and the committed frame alone must never answer it: the
        // shown-index clause of the predicate is what keeps a held frame
        // from outliving the show that committed it.
        assert!(
            !super::held_frame_committed(&session, None, 0, epoch),
            "a committed frame with no shown index misses the held-frame predicate"
        );
    }

    /// A MONOCHROME2 file of odd visible size plays, the lead's S4 ruling:
    /// its frame is the decoded Y plane alone, which the luma crop copies
    /// at any visible size, so the open does not refuse and the landing
    /// commits one exact f32 per stored Y byte, bit-identical to the
    /// reference luma crop of the same file. The colour control above
    /// refuses the same size by name.
    #[test]
    #[cfg(feature = "mpeg2-worker")]
    fn an_odd_size_monochrome2_file_opens_and_commits_its_y_plane() {
        use super::{Frame, Mpeg2Session};
        use ocelli_codec::video::mpeg2::output::visible_luma;
        let stream = {
            let bytes = mpeg2_stream();
            with_size(&bytes, 63, 64)
        };
        let declarations = VideoInstanceDeclarations {
            rows: 64,
            columns: 63,
            number_of_frames: 12,
            planar_configuration: None,
            bits_allocated: 8,
            samples_per_pixel: 1,
        };
        let mut source = match VideoSource::open_with_declarations(
            stream.clone(),
            MPEG2_MP_ML,
            8,
            Some(declarations),
        ) {
            Ok(source) => source,
            Err(refusal) => unreachable!("the odd-size mono open plays: {refusal}"),
        };
        assert!(
            source.monochrome2(),
            "the odd-size one-sample MPEG-2 open is mono"
        );
        let samples = source.table().samples().len();
        let (mut session, epoch) = mpeg2_landing_session(samples);
        let mut buffers = Buffers::default();
        assert_eq!(
            decode_and_land(&mut source, &mut session, &mut buffers, 0, epoch),
            Ok(()),
            "the odd-size mono frame decodes and lands"
        );
        // The reference: the same file's own luma crop, decoded
        // independently through the codec session.
        let table = match demux(&stream, VideoCodec::Mpeg2) {
            Ok(table) => table,
            Err(error) => unreachable!("the odd-size fixture demuxes: {error}"),
        };
        let config = table.codec_config();
        assert_eq!(
            (config.visible_size.width, config.visible_size.height),
            (63, 64),
            "the patched stream is 63 by 64"
        );
        let mut reference_session = match Mpeg2Session::open(&table, &stream) {
            Ok(session) => session,
            Err(error) => unreachable!("the reference session opens: {error}"),
        };
        let mut frame = Frame {
            width: 0,
            height: 0,
            y: Vec::new(),
            cb: Vec::new(),
            cr: Vec::new(),
        };
        match reference_session.decode_to(0, &mut frame) {
            Ok(()) => {}
            Err(error) => unreachable!("the reference decoded 0: {error}"),
        }
        let mut crop = Vec::new();
        match visible_luma(
            &frame,
            config.visible_size.width,
            config.visible_size.height,
            &mut crop,
        ) {
            Ok(()) => {}
            Err(error) => unreachable!("the reference cropped 0: {error}"),
        }
        let pixels = 63 * 64;
        let committed = committed_bits(&session);
        assert_eq!(
            committed.len(),
            pixels,
            "one exact f32 per stored Y byte at the odd size"
        );
        let expected: Vec<u32> = crop.iter().map(|byte| f32::from(*byte).to_bits()).collect();
        assert_eq!(
            committed, expected,
            "every pixel committed the file's own stored Y exactly at the odd size"
        );
    }

    /// A MONOCHROME2 commit draws through the actual video viewport, the
    /// one `Session::open_video` builds, whose LINEAR chain decides the
    /// display. The window is centre 128 and width 256, PS3.3
    /// C.11.2.1.2.1: y = ((x - (c - 0.5)) / (w - 1) + 0.5) * 255 + m, and
    /// with c = 128 and w = 256 the identity maps every stored value to
    /// itself, so a stored 78 pixel draws (78, 78, 78, 255) and studio
    /// black 16 draws (16, 16, 16, 255). The pixel positions are chosen
    /// in advance from the decoded Y plane of frame 0, the codec's own
    /// visible luma crop, not from the committed values the draw is
    /// meant to check. The commit is the real one the glue's mono
    /// landing writes, and no range expansion touches it: the window
    /// decides, the stored value stays.
    #[test]
    #[cfg(feature = "mpeg2-worker")]
    fn a_monochrome2_draw_through_the_video_viewport_displays_the_stored_values() {
        use ocelli_viewport::boundary::{KIND_SET_WINDOW, VOI_FUNCTION_LINEAR};
        let mut source = match VideoSource::open_with_declarations(
            mpeg2_stream(),
            MPEG2_MP_ML,
            8,
            Some(monochrome2_declarations()),
        ) {
            Ok(source) => source,
            Err(refusal) => unreachable!("the mono open admits one sample per pixel: {refusal}"),
        };
        let samples = source.table().samples().len();
        let mut session = match crate::session::Session::open_video(1) {
            Ok(session) => session,
            Err(_) => unreachable!("the video owner opens"),
        };
        assert!(
            session.viewport().is_video(),
            "the actual video factory opens a video owner"
        );
        let epoch = match configure_stack_of(&mut session, samples) {
            Ok(epoch) => epoch,
            Err(error) => unreachable!("the stack installs: {error:?}"),
        };
        // The window, by command: centre 128, width 256, LINEAR.
        let mut window = Vec::new();
        window.extend_from_slice(&KIND_SET_WINDOW.to_le_bytes());
        window.extend_from_slice(&session.viewport().id().to_le_bytes());
        window.extend_from_slice(&17_u32.to_le_bytes());
        window.extend_from_slice(&128.0_f64.to_le_bytes());
        window.extend_from_slice(&256.0_f64.to_le_bytes());
        window.push(VOI_FUNCTION_LINEAR);
        let len = u32::try_from(window.len()).unwrap_or(0);
        let address = session.alloc(len);
        assert_ne!(address, 0, "the command slot is free");
        if let Some(slot) = session.bulk_mut(address) {
            slot.copy_from_slice(&window);
        }
        let ticket = session.bulk_ticket();
        assert_ne!(
            session.apply_commands(ticket, len),
            0,
            "the window command applies"
        );
        assert!(
            session.bind_cpu(64.0, 64.0, 1.0).is_ok(),
            "the raster binds"
        );
        let mut buffers = Buffers::default();
        assert_eq!(
            decode_and_land(&mut source, &mut session, &mut buffers, 0, epoch),
            Ok(())
        );
        // The pixel positions are chosen in advance from the decoded Y
        // plane, the visible luma crop of frame 0 that `decode_rust`
        // wrote into the buffers, not from the committed values the draw
        // is meant to check. The comparison runs through the bits, the
        // exact u8 to f32 map, so no float equality is named.
        let at_78 = buffers
            .planes
            .iter()
            .position(|byte| *byte == 78)
            .unwrap_or_else(|| unreachable!("the decoded Y plane carries a 78 pixel"));
        let at_16 = buffers
            .planes
            .iter()
            .position(|byte| *byte == 16)
            .unwrap_or_else(|| unreachable!("the decoded Y plane carries a studio-black 16 pixel"));
        assert!(
            session.draw_committed_video().is_ok(),
            "the one-sample commit draws through the video viewport's mono route"
        );
        let drawn = session.cpu_frame();
        let level_78 = drawn.get(at_78 * 4..at_78 * 4 + 4).unwrap_or_default();
        assert_eq!(
            level_78,
            [78, 78, 78, 255],
            "PS3.3 C.11.2.1.2.1 at c 128 and w 256 displays stored 78 as 78"
        );
        let black = drawn.get(at_16 * 4..at_16 * 4 + 4).unwrap_or_default();
        assert_eq!(
            black,
            [16, 16, 16, 255],
            "the decoded studio-black 16 pixel displays 16: the commit is not range-expanded"
        );
    }

    /// The MPEG-2 colour rule, the shared rule, called with the config's
    /// two colour fields the way the reviewed signature takes them: the
    /// stream's own description, with the studio range whatever the
    /// stream signalled, and a container colour box that contradicts the
    /// stream refused by [`CONTRADICTS`], never a copied literal.
    #[test]
    fn the_colour_rule_refuses_a_container_box_that_contradicts_the_stream() {
        use ocelli_codec::video::mpeg2::colour::{CONTRADICTS, stream_colour};
        use ocelli_codec::video::{ColourDescription, ColourSource};
        let stream = ColourDescription {
            code_point_source: ColourSource::SequenceDisplayExtension,
            range_source: ColourSource::SequenceDisplayExtension,
            colour_primaries: 5,
            transfer_characteristics: 1,
            matrix_coefficients: 6,
            full_range: false,
        };
        let container = |matrix: u16, full_range: bool| ColourDescription {
            code_point_source: ColourSource::ColrBox,
            range_source: ColourSource::ColrBox,
            colour_primaries: 1,
            transfer_characteristics: 1,
            matrix_coefficients: matrix,
            full_range,
        };
        // The stream's own code points pass, and the range is always
        // studio whatever the stream signalled.
        let colour = stream_colour(Some(stream), None)
            .unwrap_or_else(|reason| unreachable!("the stream's own colour passes: {reason}"))
            .unwrap_or_else(|| unreachable!("the stream signalled code points"));
        assert!(!colour.full_range, "the range is always studio");
        assert_eq!(colour.matrix_coefficients, 6);
        // A box that contradicts the stream is refused by name: a full
        // range flag, and a matrix other than the stream's. Matrix 2,
        // unspecified, claims nothing, so a box carrying it contradicts
        // nothing.
        assert_eq!(
            stream_colour(Some(stream), Some(container(1, false))),
            Err(CONTRADICTS),
            "a box matrix other than the stream's is refused by name"
        );
        assert_eq!(
            stream_colour(Some(stream), Some(container(6, true))),
            Err(CONTRADICTS),
            "a box full range flag is refused by name"
        );
        assert!(
            stream_colour(Some(stream), Some(container(2, false))).is_ok(),
            "matrix 2 claims nothing"
        );
        // A stream that signalled no code points converts with the BT.601
        // equations the application's definition leaves to it, and a box
        // naming any other matrix is still refused.
        assert_eq!(stream_colour(None, None), Ok(None));
        assert_eq!(
            stream_colour(None, Some(container(1, false))),
            Err(CONTRADICTS),
            "the box that contradicts the inferred BT.601 is refused by name"
        );
        assert!(
            stream_colour(None, Some(container(6, false))).is_ok(),
            "a box naming the inferred BT.601 claims nothing"
        );
    }

    /// The colour rule at open, review pass 2 D2: an MPEG-2 MP4 whose
    /// container `colr` box contradicts the stream is refused by name
    /// through `VideoSource::open` itself, not only by the rule called
    /// directly. Runs in the mpeg2-worker build this test declares, the
    /// build `bin/ocelli.sh`'s test gate arm runs beside the
    /// video-worker suite.
    #[test]
    #[cfg(feature = "mpeg2-worker")]
    fn an_open_refuses_a_container_colour_box_that_contradicts_the_stream() {
        use ocelli_codec::video::mpeg2::colour::CONTRADICTS;
        // The control: the committed clip carries a `colr` nclx box at
        // byte 11763 that agrees with the stream, primaries 5, transfer
        // 1, matrix 6, studio, so the open runs the rule and accepts the
        // agreeing pair.
        assert!(
            VideoSource::open(mpeg2_stream(), MPEG2_MP_ML, 8).is_ok(),
            "a stream whose colour nothing contradicts opens"
        );
        // A box matrix other than the stream's own sequence display
        // extension, and a box full range flag over a studio stream, are
        // both refused by name with the shell's code 3.
        for (name, bytes) in [
            ("a box matrix other than the stream's", {
                let patched = mpeg2_stream();
                with_colr(&patched, 1, false)
            }),
            ("a box full range flag over a studio stream", {
                let patched = mpeg2_stream();
                with_colr(&patched, 6, true)
            }),
        ] {
            let refusal = match VideoSource::open(bytes, MPEG2_MP_ML, 8) {
                Ok(_) => unreachable!("{name} is refused at open"),
                Err(refusal) => refusal,
            };
            assert_eq!(
                refusal,
                VideoRefusal::Mpeg2(CONTRADICTS),
                "{name} is refused by name at open"
            );
            assert_eq!(refusal.code(), 3, "{name} carries the shell's code 3");
        }
        // A box that agrees with the stream opens.
        let patched = mpeg2_stream();
        assert!(
            VideoSource::open(with_colr(&patched, 6, false), MPEG2_MP_ML, 8).is_ok(),
            "colr 6 over stream 6 opens"
        );
        // The box rules over a stream with no sequence display
        // extension, whose conversion the bare open's pixel test below
        // pins to the inferred BT.601 studio: a full range box changes
        // the transform and is refused by name, a box naming another
        // matrix with it, and an unspecified matrix 2 box claims
        // nothing.
        let bare = {
            let stream = mpeg2_stream();
            without_display_extension(&stream)
        };
        assert!(
            VideoSource::open(with_colr(&bare, 2, false), MPEG2_MP_ML, 8).is_ok(),
            "colr 2, unspecified, over no description opens"
        );
        for bytes in [with_colr(&bare, 1, false), with_colr(&bare, 6, true)] {
            let refusal = match VideoSource::open(bytes, MPEG2_MP_ML, 8) {
                Ok(_) => unreachable!("a box that contradicts the inferred BT.601 is refused"),
                Err(refusal) => refusal,
            };
            assert_eq!(
                refusal,
                VideoRefusal::Mpeg2(CONTRADICTS),
                "the box that contradicts the inferred BT.601 is refused by name at open"
            );
        }
    }

    /// The colour an accepted MPEG-2 open hands the transform, review
    /// pass 3 D1: one decoded pixel read back through the source's own
    /// transform, against the BT.601 studio conversion of that pixel's
    /// Y, Cb and Cr, computed here by hand from PS3.3 C.7.6.3.1.2's
    /// `YBR_PARTIAL_422` inverse. H.262 6.3.6 gives an MPEG-2 stream no
    /// range flag, so an accepted open resolves studio, and this clip's
    /// sequence display extension and its agreeing `colr` box both name
    /// matrix 6, so the matrix is BT.601's. The inverse, shown rounded
    /// to nine decimal places for review:
    ///
    /// ```text
    /// R = 1.164415463 (Y - 16) - 0.000095036 (Cb - 128) + 1.596001878 (Cr - 128)
    /// G = 1.164415463 (Y - 16) - 0.391724564 (Cb - 128) - 0.813013368 (Cr - 128)
    /// B = 1.164415463 (Y - 16) + 2.017290682 (Cb - 128) - 0.000135273 (Cr - 128)
    /// ```
    ///
    /// A refactor that hands the transform full range replaces the
    /// 255/219 luma gain with 1, and every MPEG-2 pixel in the browser
    /// is quietly wrong while the colour rule's own tests stay green.
    /// This comparison goes red instead. The tolerance is the AC7
    /// fixture's own, [`TOLERANCE`], the same one the H.264 path's
    /// equivalent conversion test below reads back through.
    #[test]
    #[cfg(feature = "mpeg2-worker")]
    fn an_accepted_mpeg2_open_converts_one_pixel_in_its_own_studio_range() {
        let mut source = match VideoSource::open(mpeg2_stream(), MPEG2_MP_ML, 8) {
            Ok(source) => source,
            Err(refusal) => unreachable!("the mpeg2 build opens the fixture: {refusal}"),
        };
        let config = source.table().codec_config();
        let columns = usize::try_from(config.visible_size.width).unwrap_or(0);
        let rows = usize::try_from(config.visible_size.height).unwrap_or(0);
        let mut planes = Vec::new();
        source
            .decode_rust(0, &mut planes)
            .unwrap_or_else(|refusal| {
                unreachable!("the session decoded the first sample: {refusal}")
            });
        // One pixel's own three samples out of the tight visible crop,
        // the luma plane then the two chroma planes, 4:2:0's halving.
        let luma = columns * rows;
        let chroma = luma / 4;
        let y = planes.first().copied().unwrap_or(0);
        let cb = planes.get(luma).copied().unwrap_or(0);
        let cr = planes.get(luma + chroma).copied().unwrap_or(0);
        // The studio conversion by hand, the offsets and coefficients of
        // the citation above, each literal the inverse's own nearest
        // `f32`, the forms `PARTIAL_RANGE` in `ocelli-pixel` records.
        let y_prime = f32::from(y) - 16.0;
        let cb_prime = f32::from(cb) - 128.0;
        let cr_prime = f32::from(cr) - 128.0;
        let red = 1.164_415_5 * y_prime - 0.000_095_035_99 * cb_prime + 1.596_001_9 * cr_prime;
        let green = 1.164_415_5 * y_prime - 0.391_724_56 * cb_prime - 0.813_013_4 * cr_prime;
        let blue = 1.164_415_5 * y_prime + 2.017_290_6 * cb_prime - 0.000_135_273 * cr_prime;
        // The same planes through the source's own transform, the one
        // the accepted open resolved.
        let frame = VideoPlanes::I420 {
            y: planes.get(..luma).unwrap_or_default(),
            cb: planes.get(luma..luma + chroma).unwrap_or_default(),
            cr: planes.get(luma + chroma..).unwrap_or_default(),
        };
        let mut destination = vec![Rgb::BLACK; luma];
        source
            .convert(&frame, columns, &mut destination)
            .unwrap_or_else(|refusal| {
                unreachable!("the open's own transform converted: {refusal}")
            });
        let pixel = destination.first().copied().unwrap_or(Rgb::BLACK);
        assert!(
            (pixel.r - red).abs() < TOLERANCE
                && (pixel.g - green).abs() < TOLERANCE
                && (pixel.b - blue).abs() < TOLERANCE,
            "pixel 0 converted to ({}, {}, {}), but the studio conversion of \
             Y {y}, Cb {cb}, Cr {cr} is ({red}, {green}, {blue})",
            pixel.r,
            pixel.g,
            pixel.b
        );
    }

    /// The same pixel through the bare stream's open, review pass 4 S1:
    /// the fixture with no sequence display extension, which is the
    /// browser fixture's own path, `identity_mpeg2.mp4` carrying no
    /// colour description at all. Such an open hands the transform no
    /// description, and PS3.3 C.7.6.3.1.2 is then the default, by the
    /// F-242 ruling, the same BT.601 studio conversion the described
    /// open above resolves. The pixel is unchanged, pixel 0 of sample
    /// 0 keeping Y 78, Cb 226 and Cr 157, and Cb sits 98 from neutral,
    /// so a refactor that reads the absent description as full range,
    /// or as another matrix, moves the green channel by about 13
    /// levels and goes red at this tolerance.
    ///
    /// The inverse and its literals are the ones the test above cites,
    /// so they are not derived again here.
    #[test]
    #[cfg(feature = "mpeg2-worker")]
    fn an_accepted_bare_mpeg2_open_converts_one_pixel_in_its_own_studio_range() {
        let bare = {
            let stream = mpeg2_stream();
            without_display_extension(&stream)
        };
        let mut source = match VideoSource::open(bare, MPEG2_MP_ML, 8) {
            Ok(source) => source,
            Err(refusal) => unreachable!("the mpeg2 build opens the bare stream: {refusal}"),
        };
        let config = source.table().codec_config();
        let columns = usize::try_from(config.visible_size.width).unwrap_or(0);
        let rows = usize::try_from(config.visible_size.height).unwrap_or(0);
        let mut planes = Vec::new();
        source
            .decode_rust(0, &mut planes)
            .unwrap_or_else(|refusal| {
                unreachable!("the bare session decoded the first sample: {refusal}")
            });
        // One pixel's own three samples out of the tight visible crop,
        // the luma plane then the two chroma planes, 4:2:0's halving.
        let luma = columns * rows;
        let chroma = luma / 4;
        let y = planes.first().copied().unwrap_or(0);
        let cb = planes.get(luma).copied().unwrap_or(0);
        let cr = planes.get(luma + chroma).copied().unwrap_or(0);
        // The studio conversion by hand, the offsets and coefficients
        // of the citation above, the same literals as the described
        // open's test.
        let y_prime = f32::from(y) - 16.0;
        let cb_prime = f32::from(cb) - 128.0;
        let cr_prime = f32::from(cr) - 128.0;
        let red = 1.164_415_5 * y_prime - 0.000_095_035_99 * cb_prime + 1.596_001_9 * cr_prime;
        let green = 1.164_415_5 * y_prime - 0.391_724_56 * cb_prime - 0.813_013_4 * cr_prime;
        let blue = 1.164_415_5 * y_prime + 2.017_290_6 * cb_prime - 0.000_135_273 * cr_prime;
        // The same planes through the bare open's own transform, the
        // one the accepted open resolved from no description at all.
        let frame = VideoPlanes::I420 {
            y: planes.get(..luma).unwrap_or_default(),
            cb: planes.get(luma..luma + chroma).unwrap_or_default(),
            cr: planes.get(luma + chroma..).unwrap_or_default(),
        };
        let mut destination = vec![Rgb::BLACK; luma];
        source
            .convert(&frame, columns, &mut destination)
            .unwrap_or_else(|refusal| {
                unreachable!("the bare open's own transform converted: {refusal}")
            });
        let pixel = destination.first().copied().unwrap_or(Rgb::BLACK);
        assert!(
            (pixel.r - red).abs() < TOLERANCE
                && (pixel.g - green).abs() < TOLERANCE
                && (pixel.b - blue).abs() < TOLERANCE,
            "pixel 0 of the bare open converted to ({}, {}, {}), but the studio \
             conversion of Y {y}, Cb {cb}, Cr {cr} is ({red}, {green}, {blue})",
            pixel.r,
            pixel.g,
            pixel.b
        );
    }

    /// The open's session refusal carries the session's own structure
    /// name, review pass 3 S2: a 4:2:2 sequence extension is refused
    /// inside `Mpeg2Session::open`, and the refusal the shell shows is
    /// that error's `structure_name`, the session's own Table 8-5
    /// feature name, not a literal of this file's own. The demux reads
    /// no chroma format, so the patched container still reaches the
    /// session's open.
    #[test]
    #[cfg(feature = "mpeg2-worker")]
    fn an_open_refused_by_the_session_names_the_session() {
        let refused = {
            let stream = mpeg2_stream();
            with_chroma_422(&stream)
        };
        let refusal = match VideoSource::open(refused, MPEG2_MP_ML, 8) {
            Ok(_) => unreachable!("a 4:2:2 sequence is refused by the session at open"),
            Err(refusal) => refusal,
        };
        assert_eq!(
            refusal,
            VideoRefusal::Mpeg2("4:2:2 MPEG-2, which the Main profile does not code, Table 8-5,"),
            "the open carries the session's own structure name"
        );
        assert_eq!(
            refusal.code(),
            3,
            "the shell's code table names MPEG-2 as 3"
        );
    }

    /// The `Mpeg2` variant's display text carries the name, review pass 3
    /// S2: an exact string, so a format that drops the `{name}` is a
    /// failure here, and a mis-authored stream is refused by name in the
    /// browser, AC10's rule. Runs in the mpeg2-worker build, the build
    /// whose variant carries the payload.
    #[test]
    #[cfg(feature = "mpeg2-worker")]
    fn the_mpeg2_refusal_display_carries_the_structure_name() {
        assert_eq!(
            VideoRefusal::Mpeg2("MPEG-2 session").to_string(),
            "the MPEG-2 module refused MPEG-2 session",
            "the display text carries the session's own name"
        );
    }

    /// Byte patches of the committed MPEG-2 MP4, the folder viewer's own
    /// shape: the `colr` box's nclx fields, the sequence display
    /// extension's start code, and the sequence header's visible size.
    /// Each patch keeps every length, so every container still parses.
    #[cfg(feature = "mpeg2-worker")]
    fn with_colr(bytes: &[u8], matrix: u16, full_range: bool) -> Vec<u8> {
        let mut out = bytes.to_vec();
        if let Some(at) = bytes.windows(8).position(|tag| tag == b"colrnclx") {
            if let Some(field) = out.get_mut(at + 12..at + 14) {
                field.copy_from_slice(&matrix.to_be_bytes());
            }
            if let Some(flag) = out.get_mut(at + 14) {
                *flag = if full_range {
                    *flag | 0x80
                } else {
                    *flag & 0x7F
                };
            }
        }
        out
    }

    /// The stream with no colour description: each display extension's
    /// start code becomes Table 6-1's user_data_start_code, 0xB2, whose
    /// bytes a decoder skips, so the length is unchanged.
    #[cfg(feature = "mpeg2-worker")]
    fn without_display_extension(bytes: &[u8]) -> Vec<u8> {
        let mut out = bytes.to_vec();
        for at in display_extensions(bytes) {
            if let Some(code) = out.get_mut(at + 3) {
                *code = 0xB2;
            }
        }
        out
    }

    /// The stream whose sequence extensions read 4:2:2, 6.2.2.3's two
    /// `chroma_format` bits after `progressive_sequence`, set to `10` in
    /// every sequence extension the stream repeats. The demux reads no
    /// chroma format, so the container still opens as far as the session,
    /// whose open refuses it.
    #[cfg(feature = "mpeg2-worker")]
    fn with_chroma_422(bytes: &[u8]) -> Vec<u8> {
        let mut out = bytes.to_vec();
        for at in sequence_extensions(bytes) {
            if let Some(field) = out.get_mut(at + 5) {
                // The two bits are this byte's 0x04 and 0x02, the pair
                // after `progressive_sequence`, which is this stream's
                // 0x08.
                *field = (*field | 0x04) & !0x02;
            }
        }
        out
    }

    /// The starts of every sequence_extension, Table 6-2's identifier
    /// 0001 after an extension_start_code.
    #[cfg(feature = "mpeg2-worker")]
    fn sequence_extensions(bytes: &[u8]) -> Vec<usize> {
        bytes
            .windows(5)
            .enumerate()
            .filter(|(_, code)| {
                code.get(..4) == Some(&[0, 0, 1, 0xB5][..])
                    && code.get(4).is_some_and(|b| b >> 4 == 0b0001)
            })
            .map(|(at, _)| at)
            .collect()
    }

    /// The starts of every sequence_display_extension, Table 6-2's
    /// identifier 0010 after an extension_start_code.
    #[cfg(feature = "mpeg2-worker")]
    fn display_extensions(bytes: &[u8]) -> Vec<usize> {
        bytes
            .windows(5)
            .enumerate()
            .filter(|(_, code)| {
                code.get(..4) == Some(&[0, 0, 1, 0xB5][..])
                    && code.get(4).is_some_and(|b| b >> 4 == 0b0010)
            })
            .map(|(at, _)| at)
            .collect()
    }

    /// The stream with a visible size of `width` by `height` in every
    /// sequence header, 6.2.2.1's two 12 bit size values after its start
    /// code. 63 keeps 6.3.3's mb_width at 4, so the coded frame and every
    /// decoded sample stay those of the 64 by 64 clip.
    #[cfg(feature = "mpeg2-worker")]
    fn with_size(bytes: &[u8], width: u16, height: u16) -> Vec<u8> {
        let mut out = bytes.to_vec();
        let packed = [
            u8::try_from(width >> 4).unwrap_or(0),
            u8::try_from((width & 0xF) << 4 | height >> 8).unwrap_or(0),
            u8::try_from(height & 0xFF).unwrap_or(0),
        ];
        let headers: Vec<usize> = bytes
            .windows(4)
            .enumerate()
            .filter(|(_, code)| *code == [0, 0, 1, 0xB3])
            .map(|(at, _)| at)
            .collect();
        for at in headers {
            if let Some(field) = out.get_mut(at + 4..at + 7) {
                field.copy_from_slice(&packed);
            }
        }
        out
    }

    /// An odd visible size refuses at open, named once, the folder
    /// viewer's own ruling: 4:2:0's halving needs whole chroma samples,
    /// so every show of such a source would refuse anyway. Runs in the
    /// mpeg2-worker build this test declares.
    #[test]
    #[cfg(feature = "mpeg2-worker")]
    fn an_odd_visible_size_refuses_at_open_by_name() {
        for (width, height) in [(63_u16, 64_u16), (64, 63)] {
            let odd = {
                let stream = mpeg2_stream();
                with_size(&stream, width, height)
            };
            let refusal = match VideoSource::open(odd, MPEG2_MP_ML, 8) {
                Ok(_) => unreachable!("an odd visible size of {width} by {height} refuses at open"),
                Err(refusal) => refusal,
            };
            assert_eq!(
                refusal,
                VideoRefusal::Mpeg2(
                    "odd visible width or height, which the 4:2:0 conversion cannot halve",
                ),
                "the odd size of {width} by {height} is refused by name at open"
            );
            assert_eq!(refusal.code(), 3);
        }
        // The even control opens.
        assert!(VideoSource::open(mpeg2_stream(), MPEG2_MP_ML, 8).is_ok());
    }

    /// A random access sample starts a decode and every other sample
    /// continues one, AC3's `stss` facts.
    #[test]
    fn chunk_types_follow_the_random_access_flag() {
        let source = opened_gop12(8);
        assert_eq!(source.chunk_type(0), Some(ChunkType::Key));
        // Presentation 1 and 2 are the group's first two B frames and 3 is
        // the P picture, none of which the `stss` marks.
        assert_eq!(source.chunk_type(1), Some(ChunkType::Delta));
        assert_eq!(source.chunk_type(2), Some(ChunkType::Delta));
        assert_eq!(source.chunk_type(3), Some(ChunkType::Delta));
        assert_eq!(source.chunk_type(12), Some(ChunkType::Key));
        assert_eq!(source.chunk_type(60), None);
    }

    /// The output frame's own timestamp names its sample, because the queue
    /// stamps the presentation index in microseconds and the reader divides
    /// by the same million. Index 4295 stamps past a u32 of microseconds,
    /// which the earlier u32 reader refused, and the table bound of 2^21
    /// samples is the largest stamp the reader accepts, D3.
    #[test]
    fn the_timestamp_names_the_sample() {
        assert_eq!(presentation_of_timestamp_f64(0.0), 0);
        assert_eq!(presentation_of_timestamp_f64(1_000_000.0), 1);
        assert_eq!(
            presentation_of_timestamp_f64(1_999_999.0),
            1,
            "a foreign stamp names the sample it lands in"
        );
        assert_eq!(presentation_of_timestamp_f64(59_000_000.0), 59);
        // 4295 times a million is 4295000000, past u32::MAX 4294967295.
        assert_eq!(presentation_of_timestamp_f64(4_295_000_000.0), 4295);
        // The table bound: the last stamp of a 2^21 sample table names its
        // last sample, and one microsecond past the bound names none.
        assert_eq!(
            presentation_of_timestamp_f64(2_097_151_000_000.0),
            2_097_151
        );
        assert_eq!(
            presentation_of_timestamp_f64(2_097_152_000_000.0),
            usize::MAX
        );
        assert_eq!(presentation_of_timestamp_f64(-1.0), usize::MAX);
        assert_eq!(presentation_of_timestamp_f64(f64::NAN), usize::MAX);
        assert_eq!(presentation_of_timestamp_f64(f64::INFINITY), usize::MAX);
    }

    /// The states of the WebCodecs `VideoDecoder` state machine the fake
    /// honours, read from the W3C WebCodecs specification's `configure`,
    /// `decode`, `reset`, `flush` and `close` algorithms.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum FakeState {
        /// After construction or `reset`: decode refuses.
        Unconfigured,
        /// After `configure`. `key_required` holds until a key chunk is
        /// decoded, and `flush` sets it again.
        Configured { key_required: bool },
        /// After `close`: every method refuses.
        Closed,
    }

    /// A decoder honouring the WebCodecs state machine and the output
    /// rules. Decode refuses with `InvalidStateError` unless configured and
    /// with `DataError` for a delta chunk where a key chunk is required. A
    /// decoded chunk enters a queue that the tick clock drains one chunk
    /// at a time, as a browser's decoder does, and a processed picture
    /// waits, with the earliest in presentation order emitted while more
    /// than `window` wait, the reorder count of HEVC C.5.2.2 with C.5.2.3's
    /// additional bumping beside it. A key chunk after the first is an IDR
    /// here, which emits everything waiting first, C.4.4 with
    /// `no_output_of_prior_pics_flag` 0. `flush` emits everything and
    /// requires a key chunk next.
    struct FakeDecoder {
        state: FakeState,
        window: usize,
        resets: u32,
        decoded: usize,
        chunks: Vec<(usize, u64)>,
        /// Chunks handed to `decode` and not yet processed, oldest first:
        /// the decoder's queue, which the tick clock drains.
        pending: VecDeque<(ChunkType, u32)>,
        waiting: Vec<usize>,
        emitted: Vec<usize>,
        /// The presentation index of the key chunk whose pictures waiting
        /// before it are discarded instead of output, the
        /// `no_output_of_prior_pics_flag` 1 of C.4.4. The tests plant it.
        discard_waiting_at: Option<u32>,
        /// Whether a flush was issued and not yet released, R12's held
        /// open case.
        hold_flush: bool,
        /// The number of ticks one queued chunk takes to process, one as a
        /// browser's decoder is. Above one, the queue stays busy past the
        /// ceiling, R17's ceiling flush on a busy queue.
        slow: u32,
        /// The ticks counted so far, against `slow`.
        ticks: u32,
    }

    /// The stamp a chunk carries: the index times a million microseconds,
    /// the unit the output frame's own timestamp reads back.
    fn stamp(chunk: &Chunk<'_>) -> u64 {
        u64::from(chunk.index) * 1_000_000
    }

    fn invalid_state(message: &str) -> VideoRefusal {
        VideoRefusal::Decoder(decoder_sentence(Some("InvalidStateError"), Some(message)))
    }

    impl FakeDecoder {
        fn new(window: usize) -> Self {
            Self {
                state: FakeState::Unconfigured,
                window,
                resets: 0,
                decoded: 0,
                chunks: Vec::new(),
                pending: VecDeque::new(),
                waiting: Vec::new(),
                emitted: Vec::new(),
                discard_waiting_at: None,
                hold_flush: false,
                slow: 1,
                ticks: 0,
            }
        }

        /// One tick of the test's clock: the decoder processes one queued
        /// chunk, one output per decoding step, so the elapsed times count
        /// real waits and the last output advances one picture at a time.
        /// A `slow` above one spreads one chunk over that many ticks.
        fn tick(&mut self) {
            self.ticks = self.ticks.wrapping_add(1);
            if self.ticks.is_multiple_of(self.slow)
                && let Some((kind, presentation)) = self.pending.pop_front()
            {
                self.process(kind, presentation);
            }
        }

        /// Process every queued chunk at once, the answered-at-once shape
        /// [`show_with`] drives.
        fn drain(&mut self) {
            while let Some((kind, presentation)) = self.pending.pop_front() {
                self.process(kind, presentation);
            }
        }

        /// `decodeQueueSize`, the queued chunks the decoder has not yet
        /// processed.
        fn decode_queue_size(&self) -> usize {
            self.pending.len()
        }

        /// The output rules of one processed picture. A key chunk is an
        /// IDR: the pictures waiting before it are output, or discarded
        /// when the tests planted the flag 1 of C.4.4 at its presentation
        /// index.
        fn process(&mut self, kind: ChunkType, presentation: u32) {
            if kind == ChunkType::Key && self.discard_waiting_at == Some(presentation) {
                self.discard_waiting_at = None;
                self.waiting.clear();
            } else if kind == ChunkType::Key {
                self.emitted.append(&mut self.waiting);
            }
            let presentation = usize::try_from(presentation).unwrap_or(usize::MAX);
            let at = self.waiting.partition_point(|&waits| waits < presentation);
            self.waiting.insert(at, presentation);
            while self.waiting.len() > self.window {
                self.emitted.push(self.waiting.remove(0));
            }
        }

        fn flush(&mut self) -> Result<(), VideoRefusal> {
            match self.state {
                FakeState::Configured { .. } => {
                    if self.hold_flush {
                        // Held open: nothing settles until `release_flush`.
                        return Ok(());
                    }
                    self.drain();
                    self.emitted.append(&mut self.waiting);
                    self.state = FakeState::Configured { key_required: true };
                    Ok(())
                }
                _ => Err(invalid_state("flush on a decoder that is not configured")),
            }
        }

        /// Release a flush [`FakeDecoder::flush`] held open, R12's await.
        fn release_flush(&mut self) {
            self.hold_flush = false;
            self.drain();
            self.emitted.append(&mut self.waiting);
            self.state = FakeState::Configured { key_required: true };
        }

        fn close(&mut self) {
            self.waiting.clear();
            self.state = FakeState::Closed;
        }
    }

    impl DecodeTarget for FakeDecoder {
        fn configure(&mut self, _config: &DecoderConfig<'_>) -> Result<(), VideoRefusal> {
            if self.state == FakeState::Closed {
                return Err(invalid_state("configure on a closed decoder"));
            }
            self.state = FakeState::Configured { key_required: true };
            Ok(())
        }

        fn reset(&mut self) -> Result<(), VideoRefusal> {
            if self.state == FakeState::Closed {
                return Err(invalid_state("reset on a closed decoder"));
            }
            self.waiting.clear();
            // The reset algorithm discards all pending work, so the queue
            // empties with the state, and a show that replans does not
            // inherit the last one's undrained chunks.
            self.pending.clear();
            self.state = FakeState::Unconfigured;
            self.resets += 1;
            Ok(())
        }

        fn decode(&mut self, chunk: &Chunk<'_>) -> Result<(), VideoRefusal> {
            let FakeState::Configured { key_required } = self.state else {
                return Err(invalid_state("decode on a decoder that is not configured"));
            };
            if key_required && chunk.kind == ChunkType::Delta {
                return Err(VideoRefusal::Decoder(decoder_sentence(
                    Some("DataError"),
                    Some("a key chunk is required"),
                )));
            }
            self.state = FakeState::Configured {
                key_required: false,
            };
            self.decoded += 1;
            self.chunks.push((chunk.bytes.len(), stamp(chunk)));
            self.pending.push_back((chunk.kind, chunk.index));
            Ok(())
        }
    }

    /// Hand every frame the decoder emitted to the output decision, as the
    /// output callback does, receiving the show's target under its
    /// generation.
    fn hand_outputs(
        source: &mut VideoSource,
        decoder: &mut FakeDecoder,
        target: usize,
        waits: &mut Waits<u8>,
        emitted: &mut Vec<usize>,
    ) {
        for presentation in std::mem::take(&mut decoder.emitted) {
            if let OutputAction::Copy { generation } =
                on_output(source, presentation, Some(target), 1)
            {
                waits.receive(TEST_EPOCH, generation);
            }
            emitted.push(presentation);
        }
    }

    /// One show against the fake, answered at once: queue the plan, note
    /// it fed, drain the decoder's queue, and flush where the plan says
    /// so. Returns the frames emitted during the show.
    fn show_with(source: &mut VideoSource, decoder: &mut FakeDecoder, plan: Plan) -> Vec<usize> {
        if let Err(refusal) = queue(source, decoder, plan) {
            unreachable!("the plan queues: {refusal}");
        }
        source.note_fed(plan);
        if plan.flush
            && let Err(refusal) = decoder.flush()
        {
            unreachable!("the flush runs: {refusal}");
        }
        decoder.drain();
        let emitted = std::mem::take(&mut decoder.emitted);
        for &presentation in &emitted {
            let _action = on_output(source, presentation, None, 0);
        }
        if plan.flush {
            source.flush_step(FlushMoment::Issued);
        }
        emitted
    }

    /// One show driven the way the glue runs it, R14: the span is queued,
    /// and one tick of the test's clock processes one queued chunk, so the
    /// queue drains over as many ticks as the span holds and the elapsed
    /// times count real waits. Every decision is the shared
    /// [`BackstopClock`]'s, which the glue also drives, and the flush's
    /// post-steps are the shared [`VideoSource::flush_step`], so a mutant
    /// in either dies here. The loop is bounded by the ceiling, which R13
    /// guarantees settles every show, so a clock that never decides turns
    /// the bound into a failure instead of a hang. Returns the frames
    /// emitted over the show and whether the backstop flushed.
    fn driven_show(
        source: &mut VideoSource,
        decoder: &mut FakeDecoder,
        target: usize,
        plan: Plan,
    ) -> (Vec<usize>, bool) {
        if let Err(refusal) = queue(source, decoder, plan) {
            unreachable!("the plan queues: {refusal}");
        }
        source.note_fed(plan);
        let mut waits: Waits<u8> = Waits::default();
        assert_eq!(waits.begin(TEST_EPOCH, 1), Vec::<u8>::new());
        let (bound, ceiling) = source.backstop_bounds(target);
        let mut clock = BackstopClock::new(bound, ceiling);
        let budget = ceiling / clock.tick_ms() + 1;
        let mut waited = 0_u64;
        let mut emitted = Vec::new();
        let mut fired = false;
        if !plan.flush {
            loop {
                decoder.tick();
                hand_outputs(source, decoder, target, &mut waits, &mut emitted);
                let drained = decoder.decode_queue_size() == 0;
                match clock.tick(waits.received(TEST_EPOCH, 1), drained) {
                    BackstopDecision::Wait => {
                        waited += 1;
                        assert!(
                            waited < budget,
                            "the show did not settle within the ceiling"
                        );
                        continue;
                    }
                    BackstopDecision::Return => break,
                    BackstopDecision::Flush => {
                        fired = true;
                        if let Err(refusal) = decoder.flush() {
                            unreachable!("the backstop flush runs: {refusal}");
                        }
                        // The feed state drops when the flush is issued,
                        // before it settles, R12.
                        source.flush_step(FlushMoment::Issued);
                        hand_outputs(source, decoder, target, &mut waits, &mut emitted);
                        // The depth rises only when the queue had drained
                        // and the flush emitted the target, R11 and R17.
                        let verdict = waits.after_flush(TEST_EPOCH, 1);
                        source.flush_step(FlushMoment::Settled { drained, verdict });
                        break;
                    }
                }
            }
        }
        if plan.flush {
            if let Err(refusal) = decoder.flush() {
                unreachable!("the flush runs: {refusal}");
            }
            source.flush_step(FlushMoment::Issued);
            hand_outputs(source, decoder, target, &mut waits, &mut emitted);
        }
        (emitted, fired)
    }

    /// A cold show plans a reset, and the queue answers it with a reset and
    /// a configure before the first chunk, because the WebCodecs reset
    /// algorithm leaves the decoder unconfigured and decode refuses until
    /// configure returns, D1. The chunks are the plan's span in decode
    /// order, each stamped with its presentation index in microseconds.
    #[test]
    fn the_queue_configures_after_every_reset() {
        let mut source = opened_gop12(8);
        let plan = match source.plan(0) {
            Ok(plan) => plan,
            Err(refusal) => unreachable!("target 0 is inside the table: {refusal}"),
        };
        assert!(plan.reset);
        let mut decoder = FakeDecoder::new(2);
        match queue(&source, &mut decoder, plan) {
            Ok(()) => {}
            Err(refusal) => unreachable!("the cold queue queues: {refusal}"),
        }
        assert_eq!(
            decoder.state,
            FakeState::Configured {
                key_required: false
            },
            "the queue configured after the reset, and the key chunk was accepted"
        );
        assert_eq!(decoder.resets, 1);
        // Decode positions 0 to 2 name presentations 0, 3 and 1 in the
        // clip's own reorder, so the stamps name the samples they produce.
        assert_eq!(
            decoder.chunks,
            [
                (sample_len(&source, 0), 0),
                (sample_len(&source, 3), 3_000_000),
                (sample_len(&source, 1), 1_000_000),
            ]
        );
        // A continuation plan queues without a reset and the decoder stays
        // configured.
        source.note_fed(plan);
        let plan = match source.plan(1) {
            Ok(plan) => plan,
            Err(refusal) => unreachable!("target 1 is inside the table: {refusal}"),
        };
        assert!(!plan.reset);
        match queue(&source, &mut decoder, plan) {
            Ok(()) => {}
            Err(refusal) => unreachable!("the continuation queues: {refusal}"),
        }
        assert_eq!(decoder.resets, 1, "a continuation resets nothing");
        assert_eq!(
            decoder.chunks.last(),
            Some(&(sample_len(&source, 2), 2_000_000))
        );
    }

    /// The fake refuses as the specification's state machine does, so the
    /// tests above run against the states the browser has: decode before
    /// configure, a delta chunk after a flush, and anything after close.
    #[test]
    fn the_fake_decoder_refuses_as_the_specification_does() {
        let source = opened_gop12(8);
        let key = match source.sample_bytes(0) {
            Some(bytes) => Chunk {
                bytes,
                kind: ChunkType::Key,
                index: 0,
            },
            None => unreachable!("sample 0 is inside the table"),
        };
        let delta = Chunk {
            kind: ChunkType::Delta,
            index: 3,
            ..key
        };
        let config = match source.decoder_config() {
            Some(config) => config,
            None => unreachable!("the H.264 clip has a configuration"),
        };
        let mut decoder = FakeDecoder::new(2);
        let refused = decoder.decode(&key);
        assert!(
            matches!(&refused, Err(VideoRefusal::Decoder(text)) if text.starts_with("InvalidStateError: ")),
            "{refused:?}"
        );
        assert_eq!(decoder.configure(&config), Ok(()));
        assert!(decoder.decode(&delta).is_err(), "a key chunk comes first");
        assert_eq!(decoder.decode(&key), Ok(()));
        assert_eq!(decoder.decode(&delta), Ok(()));
        assert_eq!(decoder.flush(), Ok(()));
        assert_eq!(decoder.emitted, [0, 3], "the flush emits everything");
        assert!(
            decoder.decode(&delta).is_err(),
            "a flush requires a key chunk"
        );
        decoder.close();
        assert!(decoder.configure(&config).is_err());
        assert!(decoder.reset().is_err());
        assert!(decoder.flush().is_err());
    }

    /// The byte length of one sample, from the source's own table.
    fn sample_len(source: &VideoSource, presentation: usize) -> usize {
        let sample = match source.table().samples().get(presentation) {
            Some(sample) => sample,
            None => unreachable!("sample {presentation} is inside the table"),
        };
        sample.range.end - sample.range.start
    }

    /// The tight copy layouts of one 4 by 4 frame, hand-computed from the
    /// WebCodecs tight packing rule the method's doc comment cites: each
    /// plane is `sourceWidthBytes` wide with no padding and the planes
    /// follow one another.
    #[test]
    fn the_tight_copy_layouts_are_hand_computed() {
        let source = opened_gop12(8);
        let copy = [0_u8; 48];
        // I420: luma 16 bytes, then 4 Cb, then 4 Cr.
        assert_eq!(
            source.slice_copy(&copy, super::PlaneFormat::I420, 4, 4),
            Ok((
                [
                    super::RangeUsz { start: 0, end: 16 },
                    super::RangeUsz { start: 16, end: 20 }
                ],
                Some(super::RangeUsz { start: 20, end: 24 })
            ))
        );
        // NV12: the same luma, then 8 interleaved chroma pairs and no third
        // plane.
        assert_eq!(
            source.slice_copy(&copy, super::PlaneFormat::Nv12, 4, 4),
            Ok((
                [
                    super::RangeUsz { start: 0, end: 16 },
                    super::RangeUsz { start: 16, end: 24 }
                ],
                None
            ))
        );
        // I420P10: the same shape in 16-bit words, 32 bytes of luma and 8
        // bytes of chroma per plane.
        assert_eq!(
            source.slice_copy(&copy, super::PlaneFormat::I420P10, 4, 4),
            Ok((
                [
                    super::RangeUsz { start: 0, end: 32 },
                    super::RangeUsz { start: 32, end: 40 }
                ],
                Some(super::RangeUsz { start: 40, end: 48 })
            ))
        );
        // A copy shorter than the layout is refused, not truncated into.
        assert_eq!(
            source.slice_copy(&copy[..10], super::PlaneFormat::I420, 4, 4),
            Err(VideoRefusal::Format)
        );
    }

    /// The actual library wrapper uses the shared copied-plane provider.
    /// PS3.3 C.7.6.3.1.2's inverse for Y81/Cb90/Cr240 is independently
    /// recorded in the existing AC7 fixture. Trailing bytes are not pixels.
    #[test]
    fn copied_plane_provider_reaches_the_library_conversion() {
        let source = opened_gop12(8);
        let copy = [81, 81, 81, 81, 90, 240, 99];
        let mut words = vec![123];
        let planes =
            super::build_planes(&mut words, &copy, &source, super::PlaneFormat::I420, 2, 2)
                .unwrap_or_else(|error| unreachable!("valid copied planes: {error}"));
        let mut pixels = [Rgb::BLACK; 4];
        assert_eq!(source.convert(&planes, 2, &mut pixels), Ok(()));
        for pixel in pixels {
            assert!((pixel.r - 254.442_83).abs() < 0.001);
            assert!((pixel.g - (-0.484_958_68)).abs() < 0.001);
            assert!((pixel.b - (-0.985_191_4)).abs() < 0.001);
        }
        assert_eq!(words, [123]);
        assert_eq!(
            super::build_planes(
                &mut words,
                &copy[..5],
                &source,
                super::PlaneFormat::I420,
                2,
                2
            ),
            Err(VideoRefusal::Format)
        );
        let odd = [0; 11];
        let planes = super::build_planes(&mut words, &odd, &source, super::PlaneFormat::I420, 3, 3)
            .unwrap_or_else(|error| unreachable!("layout precedes geometry: {error}"));
        assert!(matches!(
            source.convert(&planes, 3, &mut [Rgb::BLACK; 9]),
            Err(VideoRefusal::Colour(_))
        ));
        assert_eq!(
            source.slice_copy(&[], super::PlaneFormat::I420P10, usize::MAX, 2),
            Err(VideoRefusal::Format)
        );
    }

    /// Asymmetric 10-bit words distinguish little-endian assembly from a
    /// byte cast or a Cb/Cr swap through the library's actual wrapper.
    #[test]
    fn copied_ten_bit_library_planes_reuse_admitted_words() {
        let source = opened_gop12(10);
        let copy = [
            0x04, 0x01, 0x08, 0x02, 0x0c, 0x03, 0xac, 0x03, 0x64, 0x01, 0xc8, 0x02,
        ];
        let mut words = Vec::with_capacity(16);
        let pointer = words.as_ptr();
        let capacity = words.capacity();
        let planes = super::build_planes(
            &mut words,
            &copy,
            &source,
            super::PlaneFormat::I420P10,
            2,
            2,
        )
        .unwrap_or_else(|error| unreachable!("valid ten-bit copy: {error}"));
        assert_eq!(
            planes,
            VideoPlanes::I420P10 {
                y: &[260, 520, 780, 940],
                cb: &[356],
                cr: &[712],
            }
        );
        assert_eq!(words.as_ptr(), pointer);
        assert_eq!(words.capacity(), capacity);
        assert_eq!(words.len(), 6);
    }

    /// The bridge's conversion is the library's, AC7's hand-computed block
    /// read back through the source: PS3.3 C.7.6.3.1.2's inverse with
    /// `Y' = 65`, `Cb' = -38` and `Cr' = 112` gives R 254.442826799,
    /// G -0.484958689 and B -0.985191397, the working recorded at the AC7
    /// fixture in `crates/ocelli-pixel/tests/color.rs`.
    #[test]
    fn the_bridge_conversion_is_the_librarys_on_the_ac7_block() {
        let source = opened_gop12(8);
        let y: Vec<u8> = vec![81, 81, 81, 81];
        let cb = [90_u8];
        let cr = [240_u8];
        let planes = VideoPlanes::I420 {
            y: &y,
            cb: &cb,
            cr: &cr,
        };
        let mut destination = [Rgb::BLACK; 4];
        assert_eq!(source.convert(&planes, 2, &mut destination), Ok(()));
        for pixel in destination {
            assert!(
                (pixel.r - 254.442_83).abs() < TOLERANCE
                    && (pixel.g - -0.484_958_7).abs() < TOLERANCE
                    && (pixel.b - -0.985_191_4).abs() < TOLERANCE,
                "was ({}, {}, {})",
                pixel.r,
                pixel.g,
                pixel.b
            );
        }
        // The committed bytes are the same four pixels in little endian
        // f32, R, G and B per pixel. The block's three channels differ, so
        // the writer's channel order is readable from the bytes against the
        // transform's own destination.
        let mut out = [0_u8; 48];
        super::write_rgb(&destination, &mut out);
        for (index, pixel) in destination.iter().enumerate() {
            let at = index * 12;
            let expected: Vec<u8> = pixel
                .r
                .to_le_bytes()
                .into_iter()
                .chain(pixel.g.to_le_bytes())
                .chain(pixel.b.to_le_bytes())
                .collect();
            assert_eq!(
                out.get(at..at + 12),
                Some(expected.as_slice()),
                "pixel {index} is not R, G, B in little endian f32"
            );
        }
    }

    /// Bits Stored must agree with the depth the decoder produced, the lead
    /// amendment of 2026-11-12, PS3.5 8.2.8: an 8-bit frame under a 10-bit
    /// data set is refused by name and not converted at one depth and
    /// shifted by the other.
    #[test]
    fn bits_stored_must_agree_with_the_decoded_depth() {
        let source = opened_gop12(10);
        let y: Vec<u8> = vec![81, 81, 81, 81];
        let cb = [90_u8];
        let cr = [240_u8];
        let planes = VideoPlanes::I420 {
            y: &y,
            cb: &cb,
            cr: &cr,
        };
        let mut destination = [Rgb::BLACK; 4];
        assert_eq!(
            source.convert(&planes, 2, &mut destination),
            Err(VideoRefusal::BitsStored {
                bits_stored: 10,
                depth: 8
            })
        );
    }

    /// The metadata the inspector reads names the stream's own facts: 60
    /// samples in an MP4 container of a 64 by 64 High profile H.264 stream
    /// with no audio, no interlace and no colour description, a 12800
    /// timescale from the `mdhd`, and the container's composition times
    /// from 1024 in steps of 512.
    #[test]
    fn the_metadata_names_the_stream() {
        let source = opened_gop12(8);
        let json = String::from_utf8(source.metadata_json());
        assert!(json.is_ok(), "the metadata writer emits UTF-8");
        let json = json.unwrap_or_default();
        for expected in [
            "\"samples\":60",
            "\"container\":\"mp4\"",
            "\"codec\":\"avc1.64",
            "\"codedWidth\":64",
            "\"codedHeight\":64",
            "\"visibleWidth\":64",
            "\"visibleHeight\":64",
            "\"audio\":false",
            "\"interlaced\":false",
            "\"timescale\":12800",
            "\"pts\":[1024,1536,",
            "31232]",
            "\"colour\":null",
        ] {
            assert!(json.contains(expected), "missing {expected} in {json}");
        }
    }

    /// Every refusal names a sentence a page can show and a stable code a
    /// shell can branch on, and no two codes collide.
    #[test]
    fn every_refusal_names_a_sentence_and_a_distinct_code() {
        let refusals = [
            VideoRefusal::NotVideoTransferSyntax,
            VideoRefusal::Demux("the sample table"),
            #[cfg(not(feature = "mpeg2-worker"))]
            VideoRefusal::Mpeg2,
            #[cfg(feature = "mpeg2-worker")]
            VideoRefusal::Mpeg2("MPEG-2 session"),
            VideoRefusal::CodedSize,
            VideoRefusal::Colour("matrix_coefficients is outside the set"),
            VideoRefusal::BitsStored {
                bits_stored: 10,
                depth: 8,
            },
            VideoRefusal::Format,
            VideoRefusal::Unsupported,
            VideoRefusal::Decoder("closed".to_owned()),
            VideoRefusal::OutOfRange,
            VideoRefusal::NoRandomAccess,
            VideoRefusal::NoParameterSets,
            VideoRefusal::Ticket,
            VideoRefusal::Busy,
            VideoRefusal::Commit,
            VideoRefusal::Superseded,
            VideoRefusal::Released,
            VideoRefusal::NoStartBeforeRasl,
            VideoRefusal::NoOutput,
        ];
        let mut codes = Vec::new();
        for refusal in refusals {
            let sentence = refusal.to_string();
            assert!(!sentence.is_empty(), "{refusal:?} names no sentence");
            codes.push(refusal.code());
        }
        let mut distinct = codes.clone();
        distinct.sort_unstable();
        distinct.dedup();
        assert_eq!(distinct.len(), codes.len(), "two refusals share a code");
    }

    /// The open group's frames plan from the previous IDR and queue as
    /// delta chunks, because a start point is the stream's own NAL rule and
    /// never the container's `stss` alone. The clip's `stss` marks decode
    /// positions 0 and 11, and the NAL types of decode position 11 are a
    /// recovery SEI and a non-IDR I picture, so presentation 12 is not a
    /// start point, R4.
    #[test]
    fn an_open_group_plans_from_the_previous_idr() {
        let source = match VideoSource::open(opengop_stream(), H264_HIGH_41, 8) {
            Ok(source) => source,
            Err(refusal) => unreachable!("the open gop clip opens: {refusal}"),
        };
        // The container marks presentation 12, the stream does not start
        // there, so the chunk is a delta and the span opens at the IDR.
        assert_eq!(source.chunk_type(12), Some(ChunkType::Delta));
        assert_eq!(source.chunk_type(0), Some(ChunkType::Key));
        let plan = match source.plan(12) {
            Ok(plan) => plan,
            Err(refusal) => unreachable!("target 12 is inside the table: {refusal}"),
        };
        assert!(plan.reset);
        assert_eq!(plan.from_decode_index, 0, "the previous IDR, not the stss");
        // Presentations 0 to 12 occupy decode positions 0 to 12, and with
        // the clip's reorder bound of 2 the decoder emits presentation 12
        // once two more pictures wait behind it, at decode position 14.
        assert_eq!(plan.through_decode_index, 14);
        // A frame after the open group still opens at the same IDR, because
        // the open I picture started no decode. Presentation 13 is decode
        // position 14 in the clip's own reorder, and presentation 15 at
        // decode position 15 is the second picture waiting behind it.
        let plan = match source.plan(13) {
            Ok(plan) => plan,
            Err(refusal) => unreachable!("target 13 is inside the table: {refusal}"),
        };
        assert_eq!(plan.from_decode_index, 0);
        assert_eq!(plan.through_decode_index, 15);
    }

    /// The anamorphic clip converts at its coded columns, D2: the demuxer's
    /// visible rectangle is the stream's own 720 by 480 and never the
    /// display form a SAR 8:9 aspect would scale to 640 by 480, so the tight
    /// copy of one frame is 518400 bytes and slices at 720 columns.
    #[test]
    fn an_anamorphic_stream_slices_at_its_coded_columns() {
        let source = match VideoSource::open(sar_stream(), H264_HIGH_41, 8) {
            Ok(source) => source,
            Err(refusal) => unreachable!("the anamorphic clip opens: {refusal}"),
        };
        let metadata = String::from_utf8(source.metadata_json()).unwrap_or_default();
        assert!(metadata.contains("\"codedWidth\":720"), "{metadata}");
        assert!(metadata.contains("\"codedHeight\":480"), "{metadata}");
        assert!(metadata.contains("\"visibleWidth\":720"), "{metadata}");
        assert!(metadata.contains("\"visibleHeight\":480"), "{metadata}");
        // 720 by 480 luma and 360 by 240 chroma, tight packed.
        let copy = [0_u8; 518_400];
        assert_eq!(
            source.slice_copy(&copy, super::PlaneFormat::I420, 720, 480),
            Ok((
                [
                    super::RangeUsz {
                        start: 0,
                        end: 345_600
                    },
                    super::RangeUsz {
                        start: 345_600,
                        end: 432_000
                    },
                ],
                Some(super::RangeUsz {
                    start: 432_000,
                    end: 518_400
                }),
            ))
        );
    }

    /// A seek in an Annex B stream whose parameter sets do not repeat
    /// in-band is refused by name, because the decoder has no description
    /// record to configure from and the start sample carries none, S5. The
    /// first group still opens, and the same stream with its parameter sets
    /// is the gop12 fixture's own MP4, which carries a description.
    #[test]
    fn a_seek_without_in_band_parameter_sets_is_refused() {
        let source =
            match VideoSource::open(annexb_without_repeated_parameter_sets(), H264_HIGH_41, 8) {
                Ok(source) => source,
                Err(refusal) => {
                    unreachable!("the stripped stream demuxes: {refusal}")
                }
            };
        // The first sample carries the clip's only parameter sets, so the
        // cold open plans.
        assert!(matches!(source.plan(0), Ok(plan) if plan.reset));
        // The second group's start sample has none, so the seek refuses.
        assert_eq!(source.plan(12), Err(VideoRefusal::NoParameterSets));
        // A continuation inside the first group is not a seek and does not
        // consult the rule.
        let mut source =
            match VideoSource::open(annexb_without_repeated_parameter_sets(), H264_HIGH_41, 8) {
                Ok(source) => source,
                Err(refusal) => {
                    unreachable!("the stripped stream demuxes: {refusal}")
                }
            };
        let plan = match source.plan(0) {
            Ok(plan) => plan,
            Err(refusal) => unreachable!("target 0 plans: {refusal}"),
        };
        source.note_fed(plan);
        // The next frames continue without a reset: no output is noted, so
        // none of them was emitted and closed, and the rule is not
        // consulted.
        for target in 1..3 {
            match source.plan(target) {
                Ok(plan) => {
                    assert!(!plan.reset, "target {target} continues");
                    source.note_fed(plan);
                }
                Err(refusal) => unreachable!("target {target} plans: {refusal}"),
            }
        }
    }

    /// A seek in an avc3 stream whose record carries no SPS and whose
    /// later start samples carry no parameter sets in band is refused by
    /// name, R20: the decoder has nothing to configure from and nothing
    /// the start sample carries to learn them from. The first group still
    /// opens, its start sample carrying the clip's only parameter sets.
    #[test]
    fn a_seek_without_any_parameter_sets_is_refused() {
        let source = match VideoSource::open(flag1_norepeat_stream(), H264_HIGH_41, 8) {
            Ok(source) => source,
            Err(refusal) => unreachable!("the stripped stream demuxes: {refusal}"),
        };
        // The first sample carries the clip's only parameter sets, so the
        // cold open plans.
        assert!(matches!(source.plan(0), Ok(plan) if plan.reset));
        // The third group's start sample has none, so the seek refuses.
        assert_eq!(source.plan(9), Err(VideoRefusal::NoParameterSets));
    }

    /// The waits of one session: a second show settles the first with its
    /// own named refusal instead of dropping its promise, and a release
    /// settles every outstanding show, D4.
    #[test]
    fn a_second_show_settles_the_first_by_name() {
        let mut waits: Waits<u8> = Waits::default();
        assert_eq!(
            waits.begin(TEST_EPOCH, 1),
            Vec::<u8>::new(),
            "nothing to supersede"
        );
        waits.arm(TEST_EPOCH, 1, 7);
        assert_eq!(
            waits.take(TEST_EPOCH, 1),
            None,
            "an outstanding show has no outcome"
        );
        assert_eq!(
            waits.begin(TEST_EPOCH, 2),
            [7],
            "the first show's handle is woken"
        );
        assert_eq!(
            waits.take(TEST_EPOCH, 1),
            Some(Err(VideoRefusal::Superseded))
        );
        assert_eq!(waits.take(TEST_EPOCH, 2), None);
        waits.remove(TEST_EPOCH, 1);
        assert_eq!(waits.take(TEST_EPOCH, 1), None, "the record is gone");
    }

    /// A release settles the show still outstanding with its own refusal,
    /// and one whose outcome was taken but whose record is not removed yet
    /// is settled too, D4. The superseded show keeps the refusal its own
    /// supersede gave it until its task resumes.
    #[test]
    fn a_release_settles_every_outstanding_show() {
        let mut waits: Waits<u8> = Waits::default();
        assert_eq!(waits.begin(TEST_EPOCH, 1), Vec::<u8>::new());
        waits.arm(TEST_EPOCH, 1, 7);
        assert_eq!(waits.begin(TEST_EPOCH, 2), [7]);
        waits.arm(TEST_EPOCH, 2, 8);
        assert_eq!(waits.refuse_all(VideoRefusal::Released), [8]);
        assert_eq!(
            waits.take(TEST_EPOCH, 1),
            Some(Err(VideoRefusal::Superseded))
        );
        assert_eq!(waits.take(TEST_EPOCH, 2), Some(Err(VideoRefusal::Released)));
        // The superseded show's task has taken its outcome but not removed
        // its record yet, which is the state a release can meet.
        assert_eq!(waits.refuse_all(VideoRefusal::Released), [7, 8]);
        assert_eq!(waits.take(TEST_EPOCH, 1), Some(Err(VideoRefusal::Released)));
        assert_eq!(waits.take(TEST_EPOCH, 2), Some(Err(VideoRefusal::Released)));
    }

    /// A show's own commit settles its own wait and leaves the others, and
    /// a removed record is settled by nothing, D4's no-race rule.
    #[test]
    fn a_commit_settles_only_its_own_generation() {
        let mut waits: Waits<u8> = Waits::default();
        assert_eq!(waits.begin(TEST_EPOCH, 1), Vec::<u8>::new());
        waits.arm(TEST_EPOCH, 1, 7);
        assert_eq!(waits.begin(TEST_EPOCH, 2), [7]);
        waits.arm(TEST_EPOCH, 2, 8);
        assert_eq!(waits.settle(TEST_EPOCH, 2, Ok(())), [8]);
        assert_eq!(waits.take(TEST_EPOCH, 2), Some(Ok(())));
        // The task removes its record once it has taken the outcome.
        waits.remove(TEST_EPOCH, 2);
        assert_eq!(
            waits.settle(TEST_EPOCH, 2, Err(VideoRefusal::Commit)),
            Vec::<u8>::new()
        );
        // The other show is untouched: it keeps the refusal its own
        // supersede gave it, not this show's.
        assert_eq!(
            waits.take(TEST_EPOCH, 1),
            Some(Err(VideoRefusal::Superseded))
        );
    }

    /// The plane format names are exactly the three 4:2:0 formats the
    /// decoder can report and everything else is refused by name.
    #[test]
    fn plane_format_names_the_three_420_formats() {
        assert_eq!(super::plane_format("I420"), Some(super::PlaneFormat::I420));
        assert_eq!(super::plane_format("NV12"), Some(super::PlaneFormat::Nv12));
        assert_eq!(
            super::plane_format("I420P10"),
            Some(super::PlaneFormat::I420P10)
        );
        assert_eq!(super::plane_format("I444"), None);
        assert_eq!(super::plane_format(""), None);
    }

    /// The byte range slice is the checked form of an index, empty when the
    /// copy is shorter than the range names.
    #[test]
    fn a_range_slice_past_the_copy_is_empty() {
        let range = super::RangeUsz { start: 2, end: 5 };
        assert_eq!(range.slice(&[0, 1, 2, 3, 4]), [2, 3, 4]);
        assert_eq!(range.slice(&[0, 1]), &[] as &[u8]);
        let past = super::RangeUsz { start: 4, end: 9 };
        assert_eq!(past.slice(&[0, 1, 2, 3, 4]), &[] as &[u8]);
    }

    /// The sample bytes come back through the source, and a dropped feed
    /// state plans from the random access point again, the flush path's
    /// rule.
    #[test]
    fn the_sample_bytes_survive_and_reset_feed_replans_cold() {
        let mut source = opened_gop12(8);
        let sample = match source.sample_bytes(0) {
            Some(bytes) => bytes,
            None => unreachable!("sample 0 is inside the table"),
        };
        let first = source.table().samples().first();
        let expected = first.map_or(0, |sample| sample.range.end - sample.range.start);
        assert_eq!(sample.len(), expected);
        assert!(!sample.is_empty());
        let plan = match source.plan(1) {
            Ok(plan) => plan,
            Err(refusal) => unreachable!("target 1 is inside the table: {refusal}"),
        };
        source.note_fed(plan);
        source.reset_feed();
        let plan = match source.plan(1) {
            Ok(plan) => plan,
            Err(refusal) => unreachable!("target 1 is inside the table: {refusal}"),
        };
        assert!(plan.reset);
        assert_eq!(plan.from_decode_index, 0);
    }

    /// The fed-through continue arm requires the target's random access
    /// point to be at or after the feed's own start since its last reset,
    /// R15: the show of 30 queues from the third group's start at decode
    /// position 24, and a show of 5 before any output would otherwise
    /// continue on a decoder that holds none of frame 5's chunks, so it
    /// plans a reset from its own group start and the frame is emitted
    /// inside the model's own span, with no backstop.
    #[test]
    fn a_show_before_any_output_replans_after_the_feed_moved_group() {
        let mut source = opened_gop12(8);
        let mut decoder = FakeDecoder::new(2);
        // The show of 30: its span is queued and noted fed, with no output
        // handed to the source, so the feed state holds the third group.
        // A cold show plans a reset from the group start at decode
        // position 24.
        let plan = match source.plan(30) {
            Ok(plan) => plan,
            Err(refusal) => unreachable!("target 30 is inside the table: {refusal}"),
        };
        assert!(plan.reset);
        assert_eq!(plan.random_access, 24);
        match queue(&source, &mut decoder, plan) {
            Ok(()) => {}
            Err(refusal) => unreachable!("the show of 30 queues: {refusal}"),
        }
        source.note_fed(plan);
        // The show of 5, before any output, plans a reset, because its
        // random access point at decode position 0 is before the feed's
        // own start at 24.
        let plan = match source.plan(5) {
            Ok(plan) => plan,
            Err(refusal) => unreachable!("target 5 is inside the table: {refusal}"),
        };
        assert!(plan.reset, "frame 5's group was never fed to the decoder");
        let (emitted, fired) = driven_show(&mut source, &mut decoder, 5, plan);
        assert!(emitted.contains(&5), "frame 5 is emitted");
        assert!(!fired, "the model emits frame 5 inside its own span");
    }

    /// HEVC Main Profile / Level 5.1, PS3.6 Table A-1.
    const HEVC_MAIN: &str = "1.2.840.10008.1.2.4.107";

    /// hevc_opengop.mp4, x265's open groups, whose third group's CRA is
    /// followed in decode order by two RASL pictures, D2. The NAL types in
    /// decode order, read from the stream's start code form with ffmpeg's
    /// `hevc_mp4toannexb`, are IDR_W_RADL 20 at decode position 0, CRA 21 at
    /// 8 and at 14, RASL_R 9 at 15 and RASL_N 8 at 16, and trailing pictures
    /// elsewhere. `ffprobe -show_packets` gives decode positions 14, 15 and
    /// 16 the presentation positions 16, 15 and 14.
    fn hevc_opengop() -> VideoSource {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../ocelli-codec/tests/fixtures/video/hevc_opengop.mp4");
        let read = std::fs::read(path);
        assert!(read.is_ok(), "the shared demux fixture is readable");
        match VideoSource::open(read.unwrap_or_default(), HEVC_MAIN, 8) {
            Ok(source) => source,
            Err(refusal) => unreachable!("the HEVC open group clip opens: {refusal}"),
        }
    }

    /// A RASL picture plans from the random access point before its CRA,
    /// because a decode that starts at the CRA drops it, H.265 8.1.3, D2.
    /// Presentations 14 and 15 are the RASL pictures of the CRA at decode
    /// position 14, so their span opens at the CRA at 8, while the CRA's
    /// own presentation 16 and the trailing presentation 13 open at their
    /// own random access points. The span ends follow the bumping rule with
    /// the clip's reorder bound of 2, worked by hand from the decode order
    /// 8 to 18 carrying presentations 8, 11, 10, 9, 13, 12, 16, 15, 14, 18
    /// and 17: presentation 14 is emitted once decode position 16 makes
    /// three pictures wait, 15 at 17, 13 at 15. A decode from 14 drops
    /// presentations 15 and 14 and emits 16 once decode positions 17 and 18
    /// wait behind it.
    #[test]
    fn a_rasl_picture_plans_from_the_irap_before_its_cra() {
        let source = hevc_opengop();
        assert_eq!(source.reorder_depth, 2);
        for (target, random_access, through) in
            [(14, 8, 16), (15, 8, 17), (16, 14, 18), (13, 8, 15)]
        {
            let plan = match source.plan(target) {
                Ok(plan) => plan,
                Err(refusal) => unreachable!("target {target} plans: {refusal}"),
            };
            assert!(plan.reset, "target {target}");
            assert_eq!(plan.random_access, random_access, "target {target}");
            assert_eq!(plan.from_decode_index, random_access, "target {target}");
            assert_eq!(plan.through_decode_index, through, "target {target}");
        }
    }

    /// The RASL rule over hand-built picture facts, one byte per decode
    /// position. An IDR at 0, a CRA at 3 with a RASL picture at 4, a BLA at
    /// 6 with a RASL picture at 7, and a CRA that follows an end of
    /// sequence NAL at 9 with a RASL picture at 10. The CRA's RASL picture
    /// opens at the IDR, the BLA's is refused because a BLA drops its RASL
    /// pictures wherever the decode starts, the EOS CRA's is refused
    /// because its `NoRaslOutputFlag` is 1, H.265 8.1.3, and a CRA with no
    /// random access point before it refuses its RASL picture by name.
    #[test]
    fn the_rasl_rule_over_hand_built_picture_facts() {
        let heads = [
            HEAD_STARTS,
            0,
            0,
            HEAD_STARTS | HEAD_CRA,
            HEAD_RASL,
            0,
            HEAD_STARTS,
            HEAD_RASL,
            0,
            HEAD_STARTS | HEAD_CRA | HEAD_EOS_CRA,
            HEAD_RASL,
            0,
        ];
        assert_eq!(random_access_in(&heads, 4), Ok(0));
        assert_eq!(random_access_in(&heads, 5), Ok(3));
        assert_eq!(random_access_in(&heads, 3), Ok(3));
        assert_eq!(
            random_access_in(&heads, 7),
            Err(VideoRefusal::NoStartBeforeRasl)
        );
        assert_eq!(random_access_in(&heads, 8), Ok(6));
        assert_eq!(
            random_access_in(&heads, 10),
            Err(VideoRefusal::NoStartBeforeRasl),
            "a CRA after an end of sequence NAL drops its RASL pictures in every decode"
        );
        assert_eq!(random_access_in(&heads, 11), Ok(9));
        let first = [HEAD_STARTS | HEAD_CRA, HEAD_RASL];
        assert_eq!(
            random_access_in(&first, 1),
            Err(VideoRefusal::NoStartBeforeRasl)
        );
        assert_eq!(
            random_access_in(&[0, HEAD_RASL], 1),
            Err(VideoRefusal::NoRandomAccess)
        );
    }

    /// The feed state's random access point skips RASL pictures, so a
    /// decode that consumed them still continues from the CRA they belong
    /// to, S1. The open group clip's decode positions 15 and 16 are the
    /// RASL pictures of the CRA at 14, and 17 onward are trailing
    /// pictures, so the last consumed start point before all of them is
    /// the CRA at 14.
    #[test]
    fn the_consumed_start_point_skips_rasl_pictures() {
        let source = hevc_opengop();
        assert_eq!(source.last_start_at_or_before(14), Some(14));
        assert_eq!(source.last_start_at_or_before(15), Some(14));
        assert_eq!(source.last_start_at_or_before(16), Some(14));
        assert_eq!(source.last_start_at_or_before(18), Some(14));
        assert_eq!(source.last_start_at_or_before(0), Some(0));
    }

    /// hevc_eos_cra.h265, the R16 stream crafted by `craft_hevc.py`: an
    /// IDR group, an end of sequence NAL unit, and a CRA group whose
    /// leading pictures are RASL, so the CRA carries NoRaslOutputFlag 1,
    /// H.265 8.1.3, and its RASL pictures are dropped in every decode.
    fn hevc_eos_cra_stream() -> Vec<u8> {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../ocelli-codec/tests/fixtures/video/hevc_eos_cra.h265");
        let read = std::fs::read(path);
        assert!(read.is_ok(), "the shared demux fixture is readable");
        read.unwrap_or_default()
    }

    /// A RASL picture of a CRA that follows an end of sequence NAL unit is
    /// refused by name, R16: the CRA drops its RASL pictures in every
    /// decode, so no decode can produce them, while the demux still tables
    /// them, because an earlier random access point exists. The CRA's
    /// decode position is 4 and its RASL pictures' 5 and 6, so their
    /// presentations are 6, 5 and 4, worked by hand from the decode order
    /// and the group's lsb values 6 to 10.
    #[test]
    fn a_rasl_of_an_end_of_sequence_cra_is_refused_by_name() {
        let source = match VideoSource::open(hevc_eos_cra_stream(), HEVC_MAIN, 8) {
            Ok(source) => source,
            Err(refusal) => unreachable!("the end of sequence clip opens: {refusal}"),
        };
        // The demux marks the CRA, which open() turns into the head byte
        // the planning rule reads.
        let cra = match source
            .table()
            .samples()
            .iter()
            .find(|sample| sample.decode_index == 4)
        {
            Some(sample) => sample,
            None => unreachable!("the CRA has a row"),
        };
        assert!(
            cra.no_rasl_output,
            "the CRA after the end of sequence marks"
        );
        for target in [4_usize, 5] {
            assert_eq!(
                source.plan(target),
                Err(VideoRefusal::NoStartBeforeRasl),
                "the RASL pictures of the end of sequence CRA are never decodable"
            );
        }
        // The CRA itself and the IDR group plan from their own starts.
        let plan = match source.plan(6) {
            Ok(plan) => plan,
            Err(refusal) => unreachable!("the CRA plans: {refusal}"),
        };
        assert_eq!(plan.random_access, 4);
        let plan = match source.plan(0) {
            Ok(plan) => plan,
            Err(refusal) => unreachable!("the IDR plans: {refusal}"),
        };
        assert_eq!(plan.random_access, 0);
    }

    /// hevc_flag1.h265, the R18 stream crafted by `craft_hevc.py`: three
    /// groups of four, the second group's IDR carrying
    /// `no_output_of_prior_pics_flag` 1 in its slice header, 7.3.6.1, and
    /// the third group opening with an end of sequence NAL unit and a CRA,
    /// which C.5.2.2 makes NoOutputOfPriorPicsFlag 1.
    fn hevc_flag1_stream() -> Vec<u8> {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../ocelli-codec/tests/fixtures/video/hevc_flag1.h265");
        let read = std::fs::read(path);
        assert!(read.is_ok(), "the shared demux fixture is readable");
        read.unwrap_or_default()
    }

    /// The HEVC flag 1 fixture: the plan ends the span before a picture
    /// that discards its waiting, whether the flag came from the slice
    /// header of the IDR at decode position 4 or from the CRA's own
    /// NoRaslOutputFlag 1 at decode position 8, C.5.2.2, R18. With the
    /// model's depth of one, presentation 3 waits when the IDR decodes and
    /// presentation 7 waits when the CRA decodes, so both spans end before
    /// their picture with the flush that outputs the waiting first, R11.
    /// Every frame is shown on the first pass, no backstop fires, and the
    /// depth is unchanged. The decoder honours the flags: whatever still
    /// waits when the discarding picture decodes is discarded, planted at
    /// presentations 4 and 8.
    #[test]
    fn an_hevc_flag_1_irap_and_an_eos_cra_flush_before_they_discard() {
        let mut source = match VideoSource::open(hevc_flag1_stream(), HEVC_MAIN, 8) {
            Ok(source) => source,
            Err(refusal) => unreachable!("the flag 1 clip opens: {refusal}"),
        };
        assert_eq!(source.reorder_depth, 1, "the table's own measured depth");
        // The cold plans of the two frames that wait at a discarding
        // picture end before it, with the flush that outputs the waiting.
        let plan = match source.plan(3) {
            Ok(plan) => plan,
            Err(refusal) => unreachable!("target 3 is inside the table: {refusal}"),
        };
        assert!(plan.flush, "the flag 1 IDR ends the span, C.4.4's shape");
        assert_eq!(plan.through_decode_index, 3);
        let plan = match source.plan(7) {
            Ok(plan) => plan,
            Err(refusal) => unreachable!("target 7 is inside the table: {refusal}"),
        };
        assert!(plan.flush, "the end of sequence CRA ends the span, C.5.2.2");
        assert_eq!(plan.through_decode_index, 7);
        let mut decoder = FakeDecoder::new(1);
        decoder.discard_waiting_at = Some(4);
        for target in 0..12_usize {
            if target == 8 {
                decoder.discard_waiting_at = Some(8);
            }
            let plan = match source.plan(target) {
                Ok(plan) => plan,
                Err(refusal) => {
                    unreachable!("target {target} is inside the table: {refusal}")
                }
            };
            let (emitted, fired) = driven_show(&mut source, &mut decoder, target, plan);
            assert!(!fired, "target {target} needed no backstop");
            assert!(emitted.contains(&target), "target {target} was emitted");
        }
        assert_eq!(source.reorder_depth, 1, "the depth is unchanged");
    }

    /// hevc_cra_flag1.mp4, the pass 7 D1 stream crafted by `craft_hevc.py`:
    /// an IDR group of four and a mid-stream CRA group, the CRA's own slice
    /// header carrying `no_output_of_prior_pics_flag` 1 with no end of
    /// sequence NAL unit before it, and its leading picture RASL. The
    /// decode order is IDR, P, P, P, CRA, RASL, P, P with the CRA's group
    /// carrying lsb 9, 10, 12 and 14, and the MP4's composition offsets
    /// match the POC order, so the presentations are the POCs.
    fn hevc_cra_flag1() -> VideoSource {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../ocelli-codec/tests/fixtures/video/hevc_cra_flag1.mp4");
        let read = std::fs::read(path);
        assert!(read.is_ok(), "the shared demux fixture is readable");
        match VideoSource::open(read.unwrap_or_default(), HEVC_MAIN, 8) {
            Ok(source) => source,
            Err(refusal) => unreachable!("the mid-stream CRA clip opens: {refusal}"),
        }
    }

    /// A mid-stream CRA with its own flag 1 keeps the decode running, D1.
    /// C.5.2.2 derives a CRA's `NoOutputOfPriorPicsFlag` from its
    /// `NoRaslOutputFlag`, and 7.4.7.1 gives the header bit its meaning for
    /// an IDR or BLA only, so the CRA's row is unmarked and the walk runs
    /// through it: the RASL picture of presentation 4 plans from the IDR at
    /// 0 and the CRA of 5 from itself, both reaching their targets with no
    /// flush. With the header bit taken as a discard, both spans end
    /// before the CRA with the flush that outputs a waiting that never
    /// holds the target. The model's depth is the signalled bound of one,
    /// so presentation 4 is emitted once the CRA waits behind it and 5
    /// once the first trailing picture does.
    #[test]
    fn a_mid_stream_cra_with_its_own_flag_1_keeps_the_decode_running() {
        let source = hevc_cra_flag1();
        assert_eq!(source.reorder_depth, 1, "the signalled bound of one");
        let cra = match source
            .table()
            .samples()
            .iter()
            .find(|sample| sample.decode_index == 4)
        {
            Some(sample) => sample,
            None => unreachable!("the CRA has a row"),
        };
        assert!(
            !cra.no_output_of_prior_pics && !cra.no_rasl_output,
            "the mid-stream CRA is unmarked"
        );
        for (target, random_access, through) in [(4_usize, 0_usize, 5_usize), (5, 4, 6)] {
            let plan = match source.plan(target) {
                Ok(plan) => plan,
                Err(refusal) => unreachable!("target {target} plans: {refusal}"),
            };
            assert_eq!(plan.random_access, random_access, "target {target}");
            assert_eq!(plan.through_decode_index, through, "target {target}");
            assert!(!plan.flush, "target {target} waits for no flush");
        }
    }

    /// The backstop's copy-in-flight reader: a show whose target's copy
    /// began is received, one without is not, and a removed record is
    /// received by nothing, Q2.
    #[test]
    fn a_copy_in_flight_is_received_until_its_record_goes() {
        let mut waits: Waits<u8> = Waits::default();
        assert_eq!(waits.begin(TEST_EPOCH, 1), Vec::<u8>::new());
        assert!(!waits.received(TEST_EPOCH, 1));
        waits.receive(TEST_EPOCH, 1);
        assert!(waits.received(TEST_EPOCH, 1));
        assert!(!waits.received(TEST_EPOCH, 2), "no record, not received");
        waits.remove(TEST_EPOCH, 1);
        assert!(!waits.received(TEST_EPOCH, 1));
    }

    /// The backstop's frame duration is the table's own: gop12's `mdhd`
    /// timescale is 12800 and its `stts` step is 512 ticks, so one frame is
    /// 512 times 1000 over 12800, 40 milliseconds, at every target,
    /// including the first, whose predecessor is read the other way. A
    /// container with no timescale has no duration of its own.
    #[test]
    fn the_frame_duration_is_the_tables_own() {
        let source = opened_gop12(8);
        assert_eq!(source.frame_duration_ms(0), Some(40));
        assert_eq!(source.frame_duration_ms(1), Some(40));
        assert_eq!(source.frame_duration_ms(59), Some(40));
        let annexb =
            match VideoSource::open(annexb_without_repeated_parameter_sets(), H264_HIGH_41, 8) {
                Ok(source) => source,
                Err(refusal) => unreachable!("the stripped stream demuxes: {refusal}"),
            };
        assert_eq!(annexb.frame_duration_ms(0), None);
    }

    /// The table's reorder depth, H.264 E.2.1's definition counted by hand:
    /// presentations in decode order 0, 1, 2 have none, 0, 3, 1, 2 has one
    /// frame, presentation 3, ahead of 1 and of 2, and 0, 3, 2, 1 has two
    /// ahead of 1.
    #[test]
    fn the_table_reorder_depth_is_counted_by_hand() {
        assert_eq!(table_reorder_depth(&[0, 1, 2]), 0);
        assert_eq!(table_reorder_depth(&[0, 3, 1, 2]), 1);
        assert_eq!(table_reorder_depth(&[0, 3, 2, 1]), 2);
        assert_eq!(table_reorder_depth(&[]), 0);
        assert_eq!(table_reorder_depth(&[2, 1, 0]), 2);
        // The deepest frame's presentation plus one has two bits set here,
        // so the count reads two tree nodes: presentations in decode order
        // 0, 1, 2, 3, 6, 5, 4, 7 put 6 and 5 ahead of 4, and 6 ahead of 5.
        assert_eq!(table_reorder_depth(&[0, 1, 2, 3, 6, 5, 4, 7]), 2);
    }

    /// The backstop's decision table, R10 and R13: a copy in flight
    /// returns at any elapsed time, the bound flushes once the queue
    /// drained, the ceiling flushes whether or not it drained, and
    /// everything else waits. The bound and ceiling are gop12's own,
    /// measured at [`VideoSource::backstop_bounds`], 200 and 1600.
    #[test]
    fn the_backstop_decision_table() {
        assert_eq!(
            backstop_decision(true, false, 0, 0, 200, 1600),
            BackstopDecision::Return
        );
        assert_eq!(
            backstop_decision(true, true, 10_000, 10_000, 200, 1600),
            BackstopDecision::Return,
            "a copy in flight is never flushed over"
        );
        assert_eq!(
            backstop_decision(false, false, 0, 0, 200, 1600),
            BackstopDecision::Wait,
            "a busy queue waits"
        );
        assert_eq!(
            backstop_decision(false, true, 0, 0, 200, 1600),
            BackstopDecision::Wait
        );
        // The not-drained branch waits whatever the drained wait has
        // reached, pinned beside its drained mirror below.
        assert_eq!(
            backstop_decision(false, false, 100, 200, 200, 1600),
            BackstopDecision::Wait
        );
        assert_eq!(
            backstop_decision(false, true, 100, 100, 200, 1600),
            BackstopDecision::Wait
        );
        assert_eq!(
            backstop_decision(false, true, 100, 200, 200, 1600),
            BackstopDecision::Flush,
            "the bound flushes a drained queue"
        );
        assert_eq!(
            backstop_decision(false, false, 1600, 0, 200, 1600),
            BackstopDecision::Flush,
            "the ceiling flushes a busy queue, R13"
        );
        assert_eq!(
            backstop_decision(false, true, 1600, 0, 200, 1600),
            BackstopDecision::Flush
        );
        assert_eq!(
            backstop_decision(false, false, 1601, 0, 200, 1600),
            BackstopDecision::Flush
        );
    }

    /// The backstop's bounds are the stream's own, R13: a frame duration
    /// the container gives is floored at the backstop floor before the
    /// bound doubles it, so gop12's 40 millisecond frames wait 200
    /// milliseconds, and the ceiling is eight bounds, 1600, which covers
    /// one group of 13 chunks drained one chunk per tick with the bound's
    /// own flush at the tick after its drain. A stream without a timescale
    /// has no duration of its own and floors the same way.
    #[test]
    fn the_backstop_bounds_are_the_streams_own() {
        let source = opened_gop12(8);
        assert_eq!(source.backstop_bounds(0), (200, 1600));
        assert_eq!(source.backstop_bounds(59), (200, 1600));
        let annexb =
            match VideoSource::open(annexb_without_repeated_parameter_sets(), H264_HIGH_41, 8) {
                Ok(source) => source,
                Err(refusal) => unreachable!("the stripped stream demuxes: {refusal}"),
            };
        assert_eq!(annexb.backstop_bounds(0), (200, 1600));
    }

    /// A busy tick between drained ones resets the drained wait, so the
    /// bound's flush needs the bound's ticks drained again: the clock's
    /// drained, busy, drained shape, pinning the reset arm of the
    /// accumulation. The bound is two ticks of one hundred milliseconds,
    /// so the first drained tick waits, a busy tick after it resets, and
    /// two further drained ticks flush.
    #[test]
    fn a_busy_tick_between_drained_ones_resets_the_drained_wait() {
        let mut clock = BackstopClock::new(200, 1600);
        assert_eq!(clock.tick(false, true), BackstopDecision::Wait);
        assert_eq!(
            clock.tick(false, false),
            BackstopDecision::Wait,
            "a busy queue waits"
        );
        assert_eq!(
            clock.tick(false, true),
            BackstopDecision::Wait,
            "the busy tick reset the drained wait"
        );
        assert_eq!(clock.tick(false, true), BackstopDecision::Flush);
    }

    /// A show arriving during a flush plans a reset, R12: the feed state
    /// drops when the flush is issued, before it settles. The driven
    /// show's flush is held open on the fake, and the next show's plan,
    /// taken while the flush is still open, is a reset from the group
    /// start rather than a continuation.
    #[test]
    fn a_show_during_a_flush_plans_a_reset() {
        let mut source = opened_gop12(8);
        let mut decoder = FakeDecoder::new(2);
        for target in 0..=2 {
            let plan = match source.plan(target) {
                Ok(plan) => plan,
                Err(refusal) => {
                    unreachable!("target {target} is inside the table: {refusal}")
                }
            };
            let _emitted = show_with(&mut source, &mut decoder, plan);
        }
        // A flush-path show issues its flush with the fake holding it open.
        let flush_plan = match source.plan(58) {
            Ok(plan) => plan,
            Err(refusal) => unreachable!("target 58 is inside the table: {refusal}"),
        };
        assert!(flush_plan.flush);
        decoder.hold_flush = true;
        let (emitted, fired) = driven_show(&mut source, &mut decoder, 58, flush_plan);
        assert!(!fired, "a planned flush is not a backstop");
        assert!(emitted.is_empty(), "the held flush settles nothing yet");
        // While the flush is open, the next show plans a reset. The state
        // the flush replaced would have continued for target 3, and for
        // target 50 of the flushed group itself, whose chunks the flush
        // made the decoder refuse until a key chunk comes.
        let plan = match source.plan(3) {
            Ok(plan) => plan,
            Err(refusal) => unreachable!("target 3 is inside the table: {refusal}"),
        };
        assert!(plan.reset, "a show during a flush plans a reset");
        assert_eq!(plan.from_decode_index, 0);
        let plan = match source.plan(50) {
            Ok(plan) => plan,
            Err(refusal) => unreachable!("target 50 is inside the table: {refusal}"),
        };
        assert!(plan.reset, "a show in the flushed group plans a reset too");
        assert_eq!(plan.from_decode_index, 48);
        // The released flush emits its span, and the show's own target is
        // among what it produced.
        decoder.release_flush();
        assert!(
            decoder.emitted.contains(&58),
            "the released flush emitted the show's target"
        );
    }

    /// The output decision copies only the current show's target and notes
    /// every output, so a frame the decoder emitted is never planned as
    /// still owed, D3.
    #[test]
    fn the_output_decision_copies_only_the_target() {
        let mut source = opened_gop12(8);
        let plan = match source.plan(0) {
            Ok(plan) => plan,
            Err(refusal) => unreachable!("target 0 plans: {refusal}"),
        };
        source.note_fed(plan);
        assert_eq!(on_output(&mut source, 0, Some(1), 4), OutputAction::Close);
        assert_eq!(
            on_output(&mut source, 1, Some(1), 4),
            OutputAction::Copy { generation: 4 }
        );
        assert_eq!(on_output(&mut source, 2, None, 4), OutputAction::Close);
        // Presentation 1 was emitted, so a show of it re-decodes, and 3 was
        // not, so it continues.
        assert!(matches!(source.plan(1), Ok(plan) if plan.reset));
        assert!(matches!(source.plan(3), Ok(plan) if !plan.reset));
    }

    /// A flush-path show waits for its target's copy to settle before it
    /// decides, D3. The table's last frame is emitted only by the flush, so
    /// when the flush settles the copy is still running, and the show's
    /// outcome is the copy's and never a no-output refusal. A show whose
    /// target the flush did not emit is refused by name, and a copy that
    /// lands later cannot commit for it.
    #[test]
    fn a_flush_path_show_waits_for_its_copy() {
        let mut source = opened_gop12(8);
        let mut decoder = FakeDecoder::new(2);
        let mut waits: Waits<u8> = Waits::default();
        let plan = match source.plan(59) {
            Ok(plan) => plan,
            Err(refusal) => unreachable!("target 59 plans: {refusal}"),
        };
        assert!(plan.flush);
        assert_eq!(waits.begin(TEST_EPOCH, 1), Vec::<u8>::new());
        waits.arm(TEST_EPOCH, 1, 7);
        assert_eq!(queue(&source, &mut decoder, plan), Ok(()));
        source.note_fed(plan);
        assert_eq!(decoder.flush(), Ok(()));
        for presentation in std::mem::take(&mut decoder.emitted) {
            if let OutputAction::Copy { generation } =
                on_output(&mut source, presentation, Some(59), 1)
            {
                waits.receive(TEST_EPOCH, generation);
            }
        }
        assert_eq!(waits.after_flush(TEST_EPOCH, 1), FlushVerdict::AwaitCopy);
        // The copy settles after the flush did, and commits.
        assert!(waits.may_commit(TEST_EPOCH, 1));
        assert_eq!(waits.settle(TEST_EPOCH, 1, Ok(())), [7]);
        assert_eq!(waits.take(TEST_EPOCH, 1), Some(Ok(())));
        waits.remove(TEST_EPOCH, 1);
        // A show whose target the flush never emitted.
        assert_eq!(waits.begin(TEST_EPOCH, 2), Vec::<u8>::new());
        waits.arm(TEST_EPOCH, 2, 8);
        assert_eq!(
            waits.after_flush(TEST_EPOCH, 2),
            FlushVerdict::Settled(Err(VideoRefusal::NoOutput))
        );
        assert!(
            !waits.may_commit(TEST_EPOCH, 2),
            "a refused show never commits later"
        );
    }

    /// A refused show never commits its frame later, D3: the commit checks
    /// the show's own outcome, so a decoder error or a later show that
    /// settles it while its copy runs stops the commit even though its
    /// generation is unchanged.
    #[test]
    fn a_refused_show_never_commits_later() {
        let mut waits: Waits<u8> = Waits::default();
        assert_eq!(waits.begin(TEST_EPOCH, 1), Vec::<u8>::new());
        waits.receive(TEST_EPOCH, 1);
        assert!(waits.may_commit(TEST_EPOCH, 1));
        assert_eq!(
            waits.refuse_all(VideoRefusal::Decoder("closed".to_owned())),
            Vec::<u8>::new()
        );
        assert!(
            !waits.may_commit(TEST_EPOCH, 1),
            "the decoder error refused it"
        );
        assert_eq!(waits.begin(TEST_EPOCH, 2), Vec::<u8>::new());
        waits.receive(TEST_EPOCH, 2);
        assert_eq!(waits.begin(TEST_EPOCH, 3), Vec::<u8>::new());
        assert!(
            !waits.may_commit(TEST_EPOCH, 2),
            "the later show superseded it"
        );
        assert!(waits.may_commit(TEST_EPOCH, 3));
        assert!(!waits.may_commit(TEST_EPOCH, 9), "no record, no commit");
    }

    /// D1's rule at the waits: the return to the displayed target retires
    /// the outstanding show, whose late copy may then neither commit nor
    /// revive the frame, and the duplicate itself answers the held frame.
    /// The glue's fast path retires through the same `refuse_all` before
    /// it answers, so the conflict settles by name instead of winning.
    #[test]
    fn a_return_to_the_visible_target_retires_the_outstanding_show() {
        let mut waits: Waits<u8> = Waits::default();
        // Show 3 is issued while frame 0 stands displayed: its wait is armed.
        assert_eq!(waits.begin(TEST_EPOCH, 1), Vec::<u8>::new());
        waits.arm(TEST_EPOCH, 1, 3);
        assert!(waits.has_outstanding(), "the seek is outstanding");
        // The duplicate of the shown frame retires it, the glue's own arm.
        assert_eq!(waits.refuse_all(VideoRefusal::Superseded), [3]);
        // The late copy may not commit, and the show settles by name.
        assert!(
            !waits.may_commit(TEST_EPOCH, 1),
            "the retired show never commits late"
        );
        assert_eq!(
            waits.take(TEST_EPOCH, 1),
            Some(Err(VideoRefusal::Superseded))
        );
        waits.remove(TEST_EPOCH, 1);
        assert!(!waits.has_outstanding(), "the removed record is gone");
        // A record that settled but was not yet removed is not outstanding:
        // the glue's take and its remove run inside one task, so the only
        // window the duplicate arm actually reads is the settled one.
        assert_eq!(waits.begin(TEST_EPOCH, 2), Vec::<u8>::new());
        assert_eq!(waits.refuse_all(VideoRefusal::Superseded), Vec::<u8>::new());
        assert!(
            !waits.has_outstanding(),
            "a settled record is not outstanding"
        );
    }

    /// The duplicate policy the glue applies, D1: the held frame answers a
    /// request for the shown sample only while no show is outstanding. A
    /// conflicting pending choice retires even when the target is already
    /// visible, so a late frame can never win.
    #[test]
    fn a_duplicate_answers_only_without_an_outstanding_show() {
        assert!(
            super::held_frame_answers(true, false),
            "the plain duplicate answers the held frame"
        );
        assert!(
            !super::held_frame_answers(true, true),
            "a conflicting pending choice retires even when the target is visible"
        );
        assert!(
            !super::held_frame_answers(false, false),
            "a different target is not a duplicate"
        );
        assert!(!super::held_frame_answers(false, true));
    }

    /// D2's deep boundary: a show generation is meaningful only within its
    /// source epoch. The replacement's same numeric generation is a
    /// different record, so an old copy neither commits into it nor
    /// settles its wait, and each epoch's receive, take and remove touch
    /// only their own record.
    #[test]
    fn a_generation_is_meaningful_only_within_its_epoch() {
        let mut waits: Waits<u8> = Waits::default();
        let (epoch_a, epoch_b) = (3_u32, 9_u32);
        // Source A, generation 1: its wait is armed, its copy not started.
        assert_eq!(waits.begin(epoch_a, 1), Vec::<u8>::new());
        waits.arm(epoch_a, 1, 3);
        // Source B replaces it and shows the same index at the same numeric
        // generation. A's record retires by name at the install.
        assert_eq!(waits.begin(epoch_b, 1), [3], "the install retires A's show");
        waits.arm(epoch_b, 1, 5);
        assert!(
            !waits.may_commit(epoch_a, 1),
            "the replaced source's show was superseded"
        );
        assert!(
            waits.may_commit(epoch_b, 1),
            "the replacement's own show commits"
        );
        // B's frame's copy began: the receive touches B's record only.
        waits.receive(epoch_b, 1);
        assert!(waits.received(epoch_b, 1));
        assert!(
            !waits.received(epoch_a, 1),
            "B's receive never marked A's record"
        );
        // A's late landing cannot settle or take B's outcome, and each
        // take reads its own epoch's refusal alone.
        assert_eq!(waits.take(epoch_b, 1), None, "B's wait is its own");
        assert_eq!(
            waits.settle(epoch_a, 1, Ok(())),
            Vec::<u8>::new(),
            "A's settled record wakes nothing"
        );
        assert_eq!(waits.take(epoch_a, 1), Some(Err(VideoRefusal::Superseded)));
        waits.remove(epoch_a, 1);
        // B's own landing settles B's wait, and its task removes its record.
        assert_eq!(waits.settle(epoch_b, 1, Ok(())), [5]);
        assert_eq!(waits.take(epoch_b, 1), Some(Ok(())));
        waits.remove(epoch_b, 1);
        // The removal is epoch-qualified too: B's removal cannot drop A's.
        assert_eq!(waits.begin(epoch_a, 2), Vec::<u8>::new());
        waits.remove(epoch_b, 2);
        assert!(
            waits.may_commit(epoch_a, 2),
            "B's removal does not touch A's record"
        );
    }

    /// The visible rectangle sets the copy's columns, D2 and S4: the 720 by
    /// 480 anamorphic frame reports displayWidth 640, and its copy is 720
    /// columns wide. A frame with no rectangle or a dimension that is not a
    /// whole unsigned long is refused.
    #[test]
    fn the_copy_extent_is_the_visible_rectangle() {
        let anamorphic = FrameGeometry {
            visible: Some((720.0, 480.0)),
            display: (640, 480),
        };
        assert_eq!(copy_extent(anamorphic), Ok((720, 480)));
        assert_eq!(
            copy_extent(FrameGeometry {
                visible: None,
                ..anamorphic
            }),
            Err(VideoRefusal::Format)
        );
        for bad in [720.5, -2.0, f64::NAN, f64::INFINITY, 4_294_967_296.0] {
            assert_eq!(
                copy_extent(FrameGeometry {
                    visible: Some((bad, 480.0)),
                    ..anamorphic
                }),
                Err(VideoRefusal::Format),
                "{bad}"
            );
        }
        assert_eq!(
            copy_extent(FrameGeometry {
                visible: Some((4_294_967_295.0, 2.0)),
                ..anamorphic
            }),
            Ok((4_294_967_295, 2))
        );
    }

    /// Every decoder refusal names the browser's own sentence, S2: the
    /// `DOMException`'s name and message when it carries them.
    #[test]
    fn a_decoder_refusal_names_the_exception() {
        assert_eq!(
            decoder_sentence(Some("InvalidStateError"), Some("Decoder is closed")),
            "InvalidStateError: Decoder is closed"
        );
        assert_eq!(
            decoder_sentence(Some("EncodingError"), None),
            "EncodingError"
        );
        assert_eq!(decoder_sentence(None, Some("bad chunk")), "bad chunk");
        assert_eq!(
            decoder_sentence(Some(""), Some("")),
            "the decoder failed without a sentence"
        );
    }

    /// The session, its stack of 60 keys and the AC7 block's copy of one
    /// 2 by 2 I420 frame: 4 luma bytes of 81, Cb 90 and Cr 240.
    fn landing_session() -> (crate::session::Session, Landing) {
        let viewport = match ocelli_viewport::commands::StackViewport::try_identity(7) {
            Ok(viewport) => viewport,
            Err(_) => unreachable!("the identity chain is in domain"),
        };
        let mut session = crate::session::Session::new(viewport);
        let epoch = match configure_stack_of(&mut session, 60) {
            Ok(epoch) => epoch,
            Err(refusal) => unreachable!("the stack installs: {refusal}"),
        };
        let landing = Landing {
            format: PlaneFormat::I420,
            columns: 2,
            rows: 2,
            size: 6,
            target: 0,
            epoch,
        };
        (session, landing)
    }

    #[test]
    fn a_held_video_requires_the_actual_committed_selection() {
        let source = opened_gop12(8);
        let (mut session, landing) = landing_session();
        let mut buffers = Buffers::default();
        assert!(!super::held_frame_committed(
            &session,
            Some(0),
            0,
            landing.epoch
        ));
        assert_eq!(
            land_frame(&mut session, &source, &mut buffers, landing, ac7_copy),
            Ok(())
        );
        assert!(super::held_frame_committed(
            &session,
            Some(0),
            0,
            landing.epoch
        ));
        // A shown index other than the committed one is not the held frame,
        // review pass 3 N1: the shown-index clause pins the commitment to
        // the sample that committed it.
        assert!(!super::held_frame_committed(
            &session,
            Some(1),
            0,
            landing.epoch
        ));
        assert!(super::held_frame_answers(
            super::held_frame_committed(&session, Some(0), 0, landing.epoch),
            false
        ));

        let scroll = |session: &mut crate::session::Session, step: i32| {
            let mut command = Vec::new();
            command.extend_from_slice(&11_u16.to_le_bytes());
            command.extend_from_slice(&session.viewport().id().to_le_bytes());
            command.extend_from_slice(&4_u32.to_le_bytes());
            command.extend_from_slice(&step.to_le_bytes());
            let address = session.alloc(12);
            let ticket = session.bulk_ticket();
            let Some(slot) = session.bulk_mut(address) else {
                unreachable!("command slot");
            };
            slot.copy_from_slice(&command);
            assert_eq!(session.apply_commands(ticket, 12), 1);
        };
        scroll(&mut session, 5);
        assert_eq!(session.viewport().scroll().index(), Some(5));
        assert!(session.last_meta().is_none());
        scroll(&mut session, -5);
        // Returning the selection does not restore the committed samples.
        assert_eq!(session.viewport().scroll().index(), Some(0));
        let held = super::held_frame_committed(&session, Some(0), 0, landing.epoch);
        assert!(!held, "historical shown0 is not a held committed frame");
        assert!(!super::held_frame_answers(held, false));
        assert!(!super::held_frame_answers(held, true));

        let mut waits: Waits<u8> = Waits::default();
        let _superseded = waits.begin(landing.epoch, 1);
        waits.arm(landing.epoch, 1, 7);
        waits.receive(landing.epoch, 1);
        assert_eq!(waits.begin(landing.epoch, 2), [7]);
        assert!(!waits.may_commit(landing.epoch, 1), "the old copy retires");
        assert_eq!(
            land_frame(&mut session, &source, &mut buffers, landing, ac7_copy),
            Ok(())
        );
        assert!(super::held_frame_committed(
            &session,
            Some(0),
            0,
            landing.epoch
        ));
        let next_epoch = configure_stack_of(&mut session, 60).unwrap_or(0);
        assert_ne!(next_epoch, landing.epoch);
        let next = Landing {
            epoch: next_epoch,
            ..landing
        };
        assert_eq!(
            land_frame(&mut session, &source, &mut buffers, next, ac7_copy),
            Ok(())
        );
        assert!(!super::held_frame_committed(
            &session,
            Some(0),
            0,
            landing.epoch
        ));
        assert!(super::held_frame_committed(
            &session,
            Some(0),
            0,
            next_epoch
        ));
    }

    fn ac7_copy(slot: &mut [u8]) -> Result<(), VideoRefusal> {
        slot.copy_from_slice(&[81, 81, 81, 81, 90, 240]);
        Ok(())
    }

    /// A copy failure never keeps the session's one bulk slot, D1 and R7:
    /// after a planted failure in the copy the slot is free, `alloc`
    /// returns one, and the next show lands and commits. The committed
    /// bytes are the AC7 block's hand-computed pixels in little endian f32.
    #[test]
    fn a_failed_copy_frees_the_slot_for_the_next_show() {
        let source = opened_gop12(8);
        let (mut session, landing) = landing_session();
        let mut buffers = Buffers::default();
        let planted = land_frame(&mut session, &source, &mut buffers, landing, |_| {
            Err(VideoRefusal::Decoder("planted copy failure".to_owned()))
        });
        assert_eq!(
            planted,
            Err(VideoRefusal::Decoder("planted copy failure".to_owned()))
        );
        assert_eq!(session.bulk_ticket(), 0, "the slot was released");
        let address = session.alloc(16);
        assert_ne!(address, 0, "alloc returns a slot after the failure");
        let ticket = session.bulk_ticket();
        assert!(session.release_bulk(ticket));
        assert_eq!(
            land_frame(&mut session, &source, &mut buffers, landing, ac7_copy),
            Ok(())
        );
        assert_eq!(session.bulk_ticket(), 0);
        assert_eq!(session.last_frame().len(), 48);
        for pixel in session.last_frame().chunks_exact(12) {
            let channel = |at: usize| {
                let bytes: [u8; 4] = match pixel.get(at..at + 4).map(<[u8; 4]>::try_from) {
                    Some(Ok(bytes)) => bytes,
                    _ => unreachable!("a pixel is 12 bytes"),
                };
                f32::from_le_bytes(bytes)
            };
            assert!((channel(0) - 254.442_83).abs() < TOLERANCE);
            assert!((channel(4) - -0.484_958_7).abs() < TOLERANCE);
            assert!((channel(8) - -0.985_191_4).abs() < TOLERANCE);
        }
    }

    /// A conversion refusal after the copy frees the slot too, and a slot
    /// some other path holds is a busy refusal that leaves that holder's
    /// slot alone, D1.
    #[test]
    fn every_landing_refusal_leaves_the_slot_free() {
        let source = opened_gop12(10);
        let (mut session, landing) = landing_session();
        let mut buffers = Buffers::default();
        assert_eq!(
            land_frame(&mut session, &source, &mut buffers, landing, ac7_copy),
            Err(VideoRefusal::BitsStored {
                bits_stored: 10,
                depth: 8
            })
        );
        assert_eq!(session.bulk_ticket(), 0);
        let short = Landing { size: 5, ..landing };
        let source = opened_gop12(8);
        assert_eq!(
            land_frame(&mut session, &source, &mut buffers, short, |_| Ok(())),
            Err(VideoRefusal::Format)
        );
        assert_eq!(session.bulk_ticket(), 0);
        let held = session.alloc(4);
        assert_ne!(held, 0);
        let ticket = session.bulk_ticket();
        assert_eq!(
            land_frame(&mut session, &source, &mut buffers, landing, ac7_copy),
            Err(VideoRefusal::Busy)
        );
        assert_eq!(session.bulk_ticket(), ticket, "the holder keeps its slot");
    }

    // The owned kind2 DICOMweb input adapter, F-241. The envelope, context
    // and identity UIDs here are synthetic, and the video payload is the
    // existing shared gop12 clip. Every positive reaches the real
    // `prepare_owned` seam and the real demux, never a mock.

    /// The requested identity triple the kind2 fixtures use.
    const STUDY_UID: &str = "2.25.101";
    const SERIES_UID: &str = "2.25.102";
    const INSTANCE_UID: &str = "2.25.103";
    /// The kind2 multipart boundary the RS fixtures use.
    const KIND2_BOUNDARY: &str = "f241kind2";

    /// One UI value padded to even length with the one trailing NUL, PS3.5 6.2.
    fn kind2_ui(text: &str) -> Vec<u8> {
        let mut value = text.as_bytes().to_vec();
        if !value.len().is_multiple_of(2) {
            value.push(0);
        }
        value
    }

    /// One short-form explicit element, even values only, PS3.5 7.1.2.
    fn kind2_short(tag: (u16, u16), vr: [u8; 2], value: &[u8]) -> Vec<u8> {
        assert!(value.len().is_multiple_of(2), "fixture values stay even");
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&tag.0.to_le_bytes());
        bytes.extend_from_slice(&tag.1.to_le_bytes());
        bytes.extend_from_slice(&vr);
        bytes.extend_from_slice(&u16::try_from(value.len()).unwrap_or(u16::MAX).to_le_bytes());
        bytes.extend_from_slice(value);
        bytes
    }

    /// One long-form explicit element, for OB and UV, PS3.5 7.1.2.
    fn kind2_long(tag: (u16, u16), vr: [u8; 2], value: &[u8]) -> Vec<u8> {
        assert!(value.len().is_multiple_of(2), "fixture values stay even");
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&tag.0.to_le_bytes());
        bytes.extend_from_slice(&tag.1.to_le_bytes());
        bytes.extend_from_slice(&vr);
        bytes.extend_from_slice(&[0, 0]);
        bytes.extend_from_slice(&u32::try_from(value.len()).unwrap_or(u32::MAX).to_le_bytes());
        bytes.extend_from_slice(value);
        bytes
    }

    /// One encapsulated Fragment Item, FFFE,E000 with an explicit length.
    fn kind2_fragment(value: &[u8]) -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&0xFFFE_u16.to_le_bytes());
        bytes.extend_from_slice(&0xE000_u16.to_le_bytes());
        bytes.extend_from_slice(&u32::try_from(value.len()).unwrap_or(u32::MAX).to_le_bytes());
        bytes.extend_from_slice(value);
        bytes
    }

    /// A conformant Part 10 video object wrapping the gop12 stream, whose
    /// data set is in ascending tag order, whose values are even, whose
    /// Meta SOP Instance UID is `meta_instance`, and whose identity triple
    /// is `study`, `series` and `instance`. The odd stream's one pad byte
    /// is trimmed by the (7FE0,0003) UV Total Length, PS3.5 A.4.
    fn kind2_part10(
        meta_instance: &str,
        ts_uid: &str,
        study: &str,
        series: &str,
        instance: &str,
        stream: &[u8],
    ) -> Vec<u8> {
        let sop_class = "1.2.840.10008.5.1.4.1.1.7";
        let mut meta_body = Vec::new();
        meta_body.extend(kind2_long((0x0002, 0x0001), *b"OB", &[0, 1]));
        meta_body.extend(kind2_short((0x0002, 0x0002), *b"UI", &kind2_ui(sop_class)));
        meta_body.extend(kind2_short(
            (0x0002, 0x0003),
            *b"UI",
            &kind2_ui(meta_instance),
        ));
        meta_body.extend(kind2_short((0x0002, 0x0010), *b"UI", &kind2_ui(ts_uid)));
        meta_body.extend(kind2_short((0x0002, 0x0012), *b"UI", &kind2_ui("2.25.2")));
        let mut bytes = vec![0_u8; 128];
        bytes.extend_from_slice(b"DICM");
        bytes.extend(kind2_short(
            (0x0002, 0x0000),
            *b"UL",
            &u32::try_from(meta_body.len())
                .unwrap_or(u32::MAX)
                .to_le_bytes(),
        ));
        bytes.extend(meta_body);
        bytes.extend(kind2_short((0x0008, 0x0016), *b"UI", &kind2_ui(sop_class)));
        bytes.extend(kind2_short((0x0008, 0x0018), *b"UI", &kind2_ui(instance)));
        bytes.extend(kind2_short((0x0020, 0x000D), *b"UI", &kind2_ui(study)));
        bytes.extend(kind2_short((0x0020, 0x000E), *b"UI", &kind2_ui(series)));
        bytes.extend(kind2_short((0x0028, 0x0002), *b"US", &3_u16.to_le_bytes()));
        bytes.extend(kind2_short((0x0028, 0x0004), *b"CS", b"YBR_PARTIAL_420 "));
        bytes.extend(kind2_short((0x0028, 0x0006), *b"US", &0_u16.to_le_bytes()));
        bytes.extend(kind2_short((0x0028, 0x0008), *b"IS", b"60"));
        bytes.extend(kind2_short((0x0028, 0x0010), *b"US", &64_u16.to_le_bytes()));
        bytes.extend(kind2_short((0x0028, 0x0011), *b"US", &64_u16.to_le_bytes()));
        bytes.extend(kind2_short((0x0028, 0x0100), *b"US", &8_u16.to_le_bytes()));
        bytes.extend(kind2_short((0x0028, 0x0101), *b"US", &8_u16.to_le_bytes()));
        bytes.extend(kind2_short((0x0028, 0x0102), *b"US", &7_u16.to_le_bytes()));
        bytes.extend(kind2_short((0x0028, 0x0103), *b"US", &0_u16.to_le_bytes()));
        if stream.len() % 2 == 1 {
            bytes.extend(kind2_long(
                (0x7FE0, 0x0003),
                *b"UV",
                &u64::try_from(stream.len())
                    .unwrap_or(u64::MAX)
                    .to_le_bytes(),
            ));
        }
        let mut padded = stream.to_vec();
        if padded.len() % 2 == 1 {
            padded.push(0);
        }
        // The encapsulated Pixel Data header: OB, two reserved bytes, and
        // the undefined length FFFFFFFF, PS3.5 7.1.2. The Basic Offset
        // Table, the fragments, and the Sequence Delimiter follow, A.4.
        bytes.extend_from_slice(&0x7FE0_u16.to_le_bytes());
        bytes.extend_from_slice(&0x0010_u16.to_le_bytes());
        bytes.extend_from_slice(b"OB");
        bytes.extend_from_slice(&[0, 0]);
        bytes.extend_from_slice(&0xFFFF_FFFF_u32.to_le_bytes());
        bytes.extend(kind2_fragment(&[]));
        bytes.extend(kind2_fragment(&padded));
        bytes.extend_from_slice(&0xFFFE_u16.to_le_bytes());
        bytes.extend_from_slice(&0xE0DD_u16.to_le_bytes());
        bytes.extend_from_slice(&0_u32.to_le_bytes());
        bytes
    }

    /// The matching Part 10 object for the standard kind2 identity triple.
    fn kind2_video_file() -> Vec<u8> {
        kind2_part10(
            INSTANCE_UID,
            H264_HIGH_41,
            STUDY_UID,
            SERIES_UID,
            INSTANCE_UID,
            &gop12_stream(),
        )
    }

    /// One owned envelope: the four little-endian words, the UTF-8 context,
    /// and the complete body.
    fn kind2_envelope(context: &str, body: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&super::dicomweb_input::ENVELOPE_MAGIC.to_le_bytes());
        out.extend_from_slice(&super::dicomweb_input::ENVELOPE_VERSION.to_le_bytes());
        out.extend_from_slice(
            &u32::try_from(context.len())
                .unwrap_or(u32::MAX)
                .to_le_bytes(),
        );
        out.extend_from_slice(&u32::try_from(body.len()).unwrap_or(u32::MAX).to_le_bytes());
        out.extend_from_slice(context.as_bytes());
        out.extend_from_slice(body);
        out
    }

    /// The exact URI context for the standard identity triple. The schema
    /// field names the TypeScript sender writes are `representation`,
    /// `expected`, `study_uid`, `series_uid` and `instance_uid`.
    fn kind2_uri_context() -> String {
        format!(
            r#"{{"representation":"uri","expected":{{"study_uid":"{STUDY_UID}","series_uid":"{SERIES_UID}","instance_uid":"{INSTANCE_UID}"}}}}"#
        )
    }

    /// The exact RS context, whose `boundary` field names the multipart
    /// boundary the body used.
    fn kind2_rs_context() -> String {
        format!(
            r#"{{"representation":"rs","expected":{{"study_uid":"{STUDY_UID}","series_uid":"{SERIES_UID}","instance_uid":"{INSTANCE_UID}"}},"boundary":"{KIND2_BOUNDARY}"}}"#
        )
    }

    /// One valid single-part RS multipart body for the composer, whose
    /// Content-Length is exact.
    fn kind2_rs_body(payload: &[u8]) -> Vec<u8> {
        let mut body = Vec::new();
        body.extend_from_slice(b"--");
        body.extend_from_slice(KIND2_BOUNDARY.as_bytes());
        body.extend_from_slice(b"\r\nContent-Type: application/dicom\r\n");
        body.extend_from_slice(b"Content-Location: /synthetic/instance\r\nContent-Length: ");
        body.extend_from_slice(payload.len().to_string().as_bytes());
        body.extend_from_slice(b"\r\n\r\n");
        body.extend_from_slice(payload);
        body.extend_from_slice(b"\r\n--");
        body.extend_from_slice(KIND2_BOUNDARY.as_bytes());
        body.extend_from_slice(b"--");
        body
    }

    /// The instance refusal's exact sentence.
    fn instance_sentence(sentence: &'static str) -> VideoRefusal {
        VideoRefusal::Instance(sentence.to_owned())
    }

    /// The URI and RS envelopes both reach the real source: sixty samples,
    /// the stream's own visible 64 by 64, and metadata whose declarations
    /// agree with the stream, so no disagreement record is emitted.
    #[test]
    fn kind2_envelopes_prepare_to_the_real_source() {
        let file = kind2_video_file();
        for envelope in [
            kind2_envelope(&kind2_uri_context(), &file),
            kind2_envelope(&kind2_rs_context(), &kind2_rs_body(&file)),
        ] {
            let source = match prepare_owned(envelope, &OwnedInput::Dicomweb) {
                Ok(source) => source,
                Err(refusal) => unreachable!("the kind2 envelope prepares: {refusal}"),
            };
            assert_eq!(source.table().samples().len(), 60, "the clip's frames");
            let metadata = source.metadata_json();
            let text = String::from_utf8(metadata).unwrap_or_default();
            assert!(
                text.contains(r#""samples":60"#)
                    && text.contains(r#""visibleWidth":64"#)
                    && text.contains(r#""visibleHeight":64"#),
                "the accepted source's own metadata: {text}"
            );
            assert!(
                !text.contains("\"disagreements\""),
                "matching identities prepare without a disagreement record: {text}"
            );
        }
    }

    /// The envelope header and bounds are checked exactly: the short
    /// header, the wrong magic, the wrong version, the context and body
    /// bounds, the truncated and trailing totals, and the non-UTF-8
    /// context each refuse with their own static sentence. The bounds are
    /// declared in the header, so no large allocation is ever built.
    #[test]
    fn the_kind2_envelope_header_and_bounds_are_checked() {
        let prepare = |bytes: &[u8]| super::dicomweb_input::prepare_dicomweb(bytes);
        assert_eq!(
            prepare(&[0_u8; 15]).err(),
            Some(instance_sentence(
                "the owned DICOMweb envelope is shorter than its 16-byte header",
            )),
        );
        let mut wrong_magic = kind2_envelope(&kind2_uri_context(), b"x");
        wrong_magic.splice(..4, 0x3152_5745_u32.to_le_bytes());
        assert_eq!(
            prepare(&wrong_magic).err(),
            Some(instance_sentence(
                "the owned DICOMweb envelope does not carry the owned envelope magic",
            )),
        );
        let mut wrong_version = kind2_envelope(&kind2_uri_context(), b"x");
        wrong_version.splice(4..8, 2_u32.to_le_bytes());
        assert_eq!(
            prepare(&wrong_version).err(),
            Some(instance_sentence(
                "the owned DICOMweb envelope version is not 1",
            )),
        );
        let mut over_context = kind2_envelope(&kind2_uri_context(), b"x");
        over_context.splice(8..12, 1025_u32.to_le_bytes());
        assert_eq!(
            prepare(&over_context).err(),
            Some(instance_sentence(
                "the owned DICOMweb envelope context exceeds 1024 bytes",
            )),
        );
        let mut over_body = kind2_envelope(&kind2_uri_context(), b"x");
        over_body.splice(12..16, 33_554_433_u32.to_le_bytes());
        assert_eq!(
            prepare(&over_body).err(),
            Some(instance_sentence(
                "the owned DICOMweb envelope body exceeds 33554432 bytes",
            )),
        );
        let mut truncated = kind2_envelope(&kind2_uri_context(), b"xxxxx");
        truncated.truncate(truncated.len() - 1);
        assert_eq!(
            prepare(&truncated).err(),
            Some(instance_sentence(
                "the owned DICOMweb envelope is shorter than its header declares",
            )),
        );
        let mut trailing = kind2_envelope(&kind2_uri_context(), b"x");
        trailing.push(0);
        assert_eq!(
            prepare(&trailing).err(),
            Some(instance_sentence(
                "the owned DICOMweb envelope carries trailing bytes after the body",
            )),
        );
        let mut not_utf8 = kind2_envelope(&kind2_uri_context(), b"x");
        if let Some(byte) = not_utf8.get_mut(16) {
            *byte = 0xFF;
        }
        assert_eq!(
            prepare(&not_utf8).err(),
            Some(instance_sentence(
                "the owned DICOMweb context is not the owned context schema",
            )),
        );
    }

    /// The context schema is strict: unknown fields, a missing expected
    /// object, a duplicated field, an explicit null boundary, a boundary on
    /// the uri representation, a missing boundary on rs, an unknown
    /// representation string, and a non-string identity field all refuse.
    #[test]
    fn the_kind2_context_schema_is_strict() {
        let prepare =
            |context: &str| super::dicomweb_input::prepare_dicomweb(&kind2_envelope(context, b"x"));
        let schema =
            instance_sentence("the owned DICOMweb context is not the owned context schema");
        assert_eq!(prepare(r#"{"representation":"uri","expected":{"study_uid":"2.25.101","series_uid":"2.25.102","instance_uid":"2.25.103"},"extra":1}"#).err(), Some(schema.clone()));
        assert_eq!(
            prepare(r#"{"representation":"uri"}"#).err(),
            Some(schema.clone())
        );
        assert_eq!(prepare(r#"{"representation":"uri","expected":{"study_uid":"2.25.101","series_uid":"2.25.102","instance_uid":"2.25.103"},"expected":{"study_uid":"2.25.101","series_uid":"2.25.102","instance_uid":"2.25.103"}}"#).err(), Some(schema.clone()));
        assert_eq!(prepare(r#"{"representation":"uri","expected":{"study_uid":"2.25.101","series_uid":"2.25.102","instance_uid":"2.25.103"},"boundary":null}"#).err(), Some(schema.clone()));
        assert_eq!(prepare(r#"{"representation":"rs","expected":{"study_uid":"2.25.101","series_uid":"2.25.102","instance_uid":"2.25.103"}}"#).err(), Some(instance_sentence("the owned DICOMweb context is missing its rs boundary")));
        assert_eq!(prepare(r#"{"representation":"uri","expected":{"study_uid":"2.25.101","series_uid":"2.25.102","instance_uid":"2.25.103"},"boundary":"f241kind2"}"#).err(), Some(instance_sentence("the owned DICOMweb context carries a boundary on the uri representation")));
        assert_eq!(prepare(r#"{"representation":"wado","expected":{"study_uid":"2.25.101","series_uid":"2.25.102","instance_uid":"2.25.103"}}"#).err(), Some(schema.clone()));
        assert_eq!(prepare(r#"{"representation":"uri","expected":{"study_uid":5,"series_uid":"2.25.102","instance_uid":"2.25.103"}}"#).err(), Some(schema));
    }

    /// The identity, File Meta and part transfer-syntax faults ride the
    /// real composer: a wrong instance value, a contradicting File Meta
    /// UID, and a quoted part transfer-syntax that disagrees with File
    /// Meta each refuse with the composer's own static sentence.
    #[test]
    fn kind2_faults_refuse_through_the_real_composer() {
        let prepare = |bytes: &[u8]| super::dicomweb_input::prepare_dicomweb(bytes);
        let wrong_instance = kind2_part10(
            "2.25.999",
            H264_HIGH_41,
            STUDY_UID,
            SERIES_UID,
            "2.25.999",
            &gop12_stream(),
        );
        assert_eq!(
            prepare(&kind2_envelope(&kind2_uri_context(), &wrong_instance)).err(),
            Some(instance_sentence(
                "parsed instance identity does not match the request",
            )),
            "a wrong dataset instance refuses through the shared identity provider",
        );
        let meta_mismatch = kind2_part10(
            "2.25.1",
            H264_HIGH_41,
            STUDY_UID,
            SERIES_UID,
            INSTANCE_UID,
            &gop12_stream(),
        );
        assert_eq!(
            prepare(&kind2_envelope(&kind2_uri_context(), &meta_mismatch)).err(),
            Some(instance_sentence(
                "File Meta MediaStorageSOPInstanceUID contradicts the requested instance identity",
            )),
            "a contradicting File Meta UID refuses",
        );
        // The RS body's part Content-Type carries a transfer-syntax
        // parameter that disagrees with File Meta, so the composer refuses
        // rather than letting the header override the body.
        let disagreeing = {
            let payload = kind2_video_file();
            let mut body = Vec::new();
            body.extend_from_slice(b"--");
            body.extend_from_slice(KIND2_BOUNDARY.as_bytes());
            body.extend_from_slice(
                b"\r\nContent-Type: application/dicom; transfer-syntax=\"1.2.840.10008.1.2.1\"\r\n",
            );
            body.extend_from_slice(b"Content-Location: /synthetic/instance\r\nContent-Length: ");
            body.extend_from_slice(payload.len().to_string().as_bytes());
            body.extend_from_slice(b"\r\n\r\n");
            body.extend_from_slice(&payload);
            body.extend_from_slice(b"\r\n--");
            body.extend_from_slice(KIND2_BOUNDARY.as_bytes());
            body.extend_from_slice(b"--");
            body
        };
        assert_eq!(
            prepare(&kind2_envelope(&kind2_rs_context(), &disagreeing)).err(),
            Some(instance_sentence(
                "the part transfer-syntax parameter disagrees with the File Meta transfer syntax",
            )),
            "a disagreeing part transfer-syntax refuses",
        );
    }

    /// The private kinds route through one shared body: kind 0 keeps the
    /// compatibility auxiliaries, kinds 1 and 2 refuse any auxiliary, and
    /// an unknown kind refuses by name.
    #[test]
    fn owned_input_of_kind_routes_the_private_kinds() {
        assert_eq!(
            owned_input_of_kind(0, H264_HIGH_41.to_owned(), 8),
            Ok(OwnedInput::Raw {
                uid: H264_HIGH_41.to_owned(),
                bits_stored: 8,
            }),
        );
        assert_eq!(
            owned_input_of_kind(1, String::new(), 0),
            Ok(OwnedInput::Instance)
        );
        assert_eq!(
            owned_input_of_kind(2, String::new(), 0),
            Ok(OwnedInput::Dicomweb)
        );
        assert_eq!(
            owned_input_of_kind(1, "2.25.1".to_owned(), 0).err(),
            Some(instance_sentence(
                "a Part 10 input carries no uid and no bitsStored auxiliaries, the body \
                 supplies its own",
            )),
        );
        assert_eq!(
            owned_input_of_kind(2, String::new(), 5).err(),
            Some(instance_sentence(
                "a DICOMweb input carries no uid and no bitsStored auxiliaries, the \
                 envelope supplies the identity",
            )),
        );
        assert_eq!(
            owned_input_of_kind(3, String::new(), 0).err(),
            Some(instance_sentence(
                "the video input kind is not 0 for a raw stream, 1 for a Part 10 \
                 instance, or 2 for a DICOMweb response",
            )),
        );
    }

    /// An owned kind2 refusal stamps the intent exactly once: the claim
    /// consumed the vector and advanced the intent before any validation,
    /// the preparation of that SAME claimed vector refused without
    /// stamping again, and neither a replay nor a genuinely foreign
    /// ticket stamped. The source-retention and retirement this stamp
    /// causes are decided by the wasm install pipeline past the native
    /// seam, so the name's claim about the source is the pipeline's own
    /// guarantee this test does not reach.
    #[test]
    fn an_owned_kind2_refusal_stamps_the_intent_exactly_once() {
        let malformed = {
            let mut envelope = kind2_envelope(&kind2_uri_context(), b"x");
            envelope.splice(..4, 0_u32.to_le_bytes());
            envelope
        };
        let (mut session, ticket) = bulk_session(&malformed);
        let intent = std::cell::Cell::new(0_u64);
        let claimed = claim_owned_bytes(
            &mut session,
            &intent,
            ticket,
            u32::try_from(malformed.len()).unwrap_or(u32::MAX),
        );
        let Ok(claimed) = claimed else {
            unreachable!("the owned claim takes the vector")
        };
        assert_eq!(claimed, malformed, "the claimed vector is the envelope");
        assert_eq!(intent.get(), 1, "the claim stamped exactly once");
        assert!(matches!(
            prepare_owned(claimed, &OwnedInput::Dicomweb),
            Err(VideoRefusal::Instance(_))
        ));
        assert_eq!(intent.get(), 1, "the preparation never stamped");
        assert_eq!(
            claim_owned_bytes(&mut session, &intent, ticket, 4),
            Err(VideoRefusal::Ticket),
            "the replay refuses",
        );
        assert_eq!(intent.get(), 1, "the replay never stamped");
        // A genuinely foreign claim: another session with its own live
        // bulk, probed with a ticket that is not its own. It refuses 13,
        // moves nothing, and leaves both slots intact: the foreign
        // session's own ticket still claims, and this session's slot was
        // already consumed, so the replay refusal still holds.
        let (mut other, foreign) = bulk_session(&[1, 2, 3, 4]);
        assert_eq!(
            claim_owned_bytes(&mut other, &intent, foreign.wrapping_add(1), 4),
            Err(VideoRefusal::Ticket),
            "a foreign ticket neither claims nor steals",
        );
        assert_eq!(intent.get(), 1, "the foreign claim never stamped");
        let kept = claim_owned_bytes(&mut other, &intent, foreign, 4);
        let Ok(kept) = kept else {
            unreachable!("the foreign session's own ticket still claims")
        };
        assert_eq!(kept, vec![1, 2, 3, 4], "the foreign slot was not stolen");
        assert_eq!(
            intent.get(),
            2,
            "only the foreign session's own claim stamped"
        );
    }
    /// An older pending kind2 intent loses to a newer claim: the first
    /// claim's stamp is the intent a later claim supersedes, and the
    /// pipeline's own comparison retires the stale candidate while the
    /// last accepted source's epoch keeps its value. The install itself is
    /// wasm-only, so this asserts the intent arithmetic the comparison
    /// reads, modelled beside the real claims over the real claimed
    /// vectors.
    #[test]
    fn an_older_pending_kind2_intent_loses_to_a_newer_claim() {
        let malformed = {
            let mut envelope = kind2_envelope(&kind2_uri_context(), b"x");
            envelope.splice(12..16, 99_u32.to_le_bytes());
            envelope
        };
        let (mut first, first_ticket) = bulk_session(&malformed);
        let intent = std::cell::Cell::new(0_u64);
        let first_claim = claim_owned_bytes(
            &mut first,
            &intent,
            first_ticket,
            u32::try_from(malformed.len()).unwrap_or(u32::MAX),
        );
        let Ok(first_claimed) = first_claim else {
            unreachable!("the older claim took its vector")
        };
        assert_eq!(first_claimed, malformed);
        assert_eq!(intent.get(), 1);
        assert!(matches!(
            prepare_owned(first_claimed, &OwnedInput::Dicomweb),
            Err(VideoRefusal::Instance(_))
        ));
        let second_envelope = kind2_video_file();
        let (mut second, second_ticket) = bulk_session(&second_envelope);
        let second_claim = claim_owned_bytes(
            &mut second,
            &intent,
            second_ticket,
            u32::try_from(second_envelope.len()).unwrap_or(u32::MAX),
        );
        let Ok(second_claimed) = second_claim else {
            unreachable!("the newer claim took its vector")
        };
        assert_eq!(second_claimed, second_envelope);
        assert_eq!(intent.get(), 2, "the newer claim superseded");
        // A candidate still holding intent 1 no longer matches the shared
        // intent, which is exactly the comparison the install pipeline
        // makes before it may touch the accepted session.
        assert_ne!(intent.get(), 1, "the older pending intent lost");
    }

    /// The kind2 envelope path's own version guard: a bad version over an
    /// otherwise fully valid, conformant kind2 body refuses with the
    /// version sentence, and nothing earlier or later. This is the new
    /// adapter's own discriminator, distinct from the claim's historical
    /// wrap law.
    #[test]
    fn a_bad_version_over_a_valid_kind2_body_refuses_by_version() {
        let valid = kind2_video_file();
        let mut bad_version = kind2_envelope(&kind2_uri_context(), &valid);
        bad_version.splice(4..8, 2_u32.to_le_bytes());
        assert_eq!(
            super::dicomweb_input::prepare_dicomweb(&bad_version).err(),
            Some(instance_sentence(
                "the owned DICOMweb envelope version is not 1",
            )),
            "the version guard refuses the otherwise valid envelope",
        );
    }

    /// The kind2 constants are the documented sender contract: the magic
    /// word, the version, the 16-byte header, the 1024-byte context bound,
    /// the 33554432-byte body bound, and the 33555472-byte envelope bound.
    #[test]
    fn the_kind2_constants_are_the_documented_sender_contract() {
        assert_eq!(super::dicomweb_input::ENVELOPE_MAGIC, 0x3152_5744);
        assert_eq!(super::dicomweb_input::ENVELOPE_VERSION, 1);
        assert_eq!(super::dicomweb_input::ENVELOPE_HEADER_BYTES, 16);
        assert_eq!(super::dicomweb_input::CONTEXT_MAX_BYTES, 1024);
        assert_eq!(super::dicomweb_input::BODY_MAX_BYTES, 33_554_432);
        assert_eq!(super::dicomweb_input::ENVELOPE_MAX_BYTES, 33_555_472);
        assert_eq!(
            super::dicomweb_input::ENVELOPE_MAX_BYTES,
            super::dicomweb_input::ENVELOPE_HEADER_BYTES
                + super::dicomweb_input::CONTEXT_MAX_BYTES
                + super::dicomweb_input::BODY_MAX_BYTES,
        );
    }

    /// The three forbidden context JSON shapes refuse even over a fully
    /// valid kind2 body: a representation as an externally tagged object,
    /// the expected identity as a positional array, and the whole context
    /// as a two-element array. Each rides the real `prepare_owned` seam
    /// with the valid URI body, so the composer cannot mask the schema
    /// verdict and a prepared success is itself the failure.
    #[test]
    fn the_forbidden_context_shapes_refuse_over_a_valid_body() {
        let file = kind2_video_file();
        let schema =
            instance_sentence("the owned DICOMweb context is not the owned context schema");
        for (name, context) in [
            (
                "representation object",
                r#"{"representation":{"uri":null},"expected":{"study_uid":"2.25.101","series_uid":"2.25.102","instance_uid":"2.25.103"}}"#,
            ),
            (
                "expected array",
                r#"{"representation":"uri","expected":["2.25.101","2.25.102","2.25.103"]}"#,
            ),
            (
                "whole context array",
                r#"["uri",["2.25.101","2.25.102","2.25.103"]]"#,
            ),
        ] {
            let envelope = kind2_envelope(context, &file);
            assert_eq!(
                prepare_owned(envelope, &OwnedInput::Dicomweb).err(),
                Some(schema.clone()),
                "{name} refuses over a valid body",
            );
        }
    }

    /// Duplicate context fields still refuse over a valid body: a
    /// duplicated outer `representation`, a duplicated nested `study_uid`,
    /// and a duplicated `boundary` on the rs representation. The verdict
    /// stays with the typed read of the raw context bytes, so no shape
    /// check may erase a duplicate key.
    #[test]
    fn duplicate_context_fields_still_refuse_over_a_valid_body() {
        let file = kind2_video_file();
        let schema =
            instance_sentence("the owned DICOMweb context is not the owned context schema");
        let triple = r#""study_uid":"2.25.101","series_uid":"2.25.102","instance_uid":"2.25.103""#;
        for (name, body, context) in [
            (
                "duplicated representation",
                &file,
                format!(
                    r#"{{"representation":"uri","representation":"rs","expected":{{{triple}}}}}"#
                ),
            ),
            (
                "duplicated study_uid",
                &file,
                format!(
                    r#"{{"representation":"uri","expected":{{"study_uid":"2.25.101","study_uid":"2.25.101",{triple}}}}}"#
                ),
            ),
            (
                "duplicated rs boundary",
                &kind2_rs_body(&file),
                format!(
                    r#"{{"representation":"rs","expected":{{{triple}}},"boundary":"{KIND2_BOUNDARY}","boundary":"{KIND2_BOUNDARY}"}}"#
                ),
            ),
        ] {
            let envelope = kind2_envelope(&context, body);
            assert_eq!(
                prepare_owned(envelope, &OwnedInput::Dicomweb).err(),
                Some(schema.clone()),
                "{name} refuses over a valid body",
            );
        }
    }

    /// F-241 checkpoint C3. The actual Session query adapter, proved
    /// against a real session: a real bulk alloc, a real stack install
    /// through [`configure_stack_of`], a real Scroll through the command
    /// path, and a real commit through `commit_selected_frame`. Every
    /// test below calls the same [`video_query_readback`] body the wasm
    /// export calls, with the tri-state [`VideoQuerySource`] each case
    /// names, and no modelled stand-in exists.
    mod query_adapter {
        use std::cell::Cell;

        use ocelli_viewport::boundary::{
            KIND_SCROLL, KIND_SET_INVERT, KIND_SET_WINDOW, VOI_FUNCTION_LINEAR,
        };

        use super::{
            super::{VideoQuerySource, video_query_readback},
            configure_stack_of,
        };

        /// The library's own viewport id, the one the actual session
        /// singleton and every command in these fixtures address.
        const VIEWPORT: u16 = 1;

        /// The committed fixture, the plan's 3x2 interleaved RGB image,
        /// row-major triples. 300 is above 255 and -3.5 below 0, and the
        /// commit stores the raw f32 samples with no window or clip.
        const FIXTURE: [f32; 18] = [
            10.0, 20.0, 300.0, 20.0, 40.0, -3.5, 30.0, 60.0, 9.0, 40.0, 80.0, 12.0, 50.0, 100.0,
            15.0, 60.0, 120.0, 18.0,
        ];

        /// The committed sample index the first scroll lands on.
        const VISIBLE: u32 = 3;
        /// A later index the second scroll moves to, never committed
        /// until the test commits it.
        const LATER: u32 = 5;
        /// The safe-integer request id and revision the packets echo.
        const REQUEST_ID: u64 = 7;
        const REVISION: u64 = 1 << 40;

        /// One real session from the actual production video factory,
        /// `Session::open_video(1)`, with the six-key stack installed,
        /// the selection scrolled to [`VISIBLE`] and the fixture
        /// committed there. Returns the session and the accepted epoch.
        /// The video owner's converted policy is asserted, so this
        /// fixture exercises the same route the accepted window owner
        /// proves, not a generic identity viewport.
        fn committed_video_session() -> (crate::session::Session, u32) {
            let mut session = match crate::session::Session::open_video(VIEWPORT) {
                Ok(session) => session,
                Err(_) => unreachable!("the video owner opens"),
            };
            assert!(
                session.viewport().is_video(),
                "the actual video factory opens a video owner"
            );
            assert!(session.bind_cpu(1.0, 1.0, 1.0).is_ok());
            let epoch = match configure_stack_of(&mut session, 6) {
                Ok(epoch) => epoch,
                Err(error) => unreachable!("the stack installs: {error:?}"),
            };
            scroll_to(&mut session, VISIBLE);
            commit_fixture(&mut session, VISIBLE, epoch);
            (session, epoch)
        }

        /// Apply one command buffer through the session's own bulk slot
        /// and command path.
        fn apply(session: &mut crate::session::Session, command: &[u8]) {
            let len = u32::try_from(command.len()).unwrap_or(0);
            let address = session.alloc(len);
            assert_ne!(address, 0, "the slot is free for the command");
            if let Some(slot) = session.bulk_mut(address) {
                slot.copy_from_slice(command);
            }
            let ticket = session.bulk_ticket();
            assert_ne!(
                session.apply_commands(ticket, len),
                0,
                "the command applies"
            );
        }

        /// One real Scroll command, kind 11, through the session's own
        /// command path. The payload is a RELATIVE step, so this computes
        /// the checked delta from the current selection to the target.
        fn scroll_to(session: &mut crate::session::Session, index: u32) {
            let current = session.viewport().scroll().index().unwrap_or(0);
            let delta = i32::try_from(index)
                .unwrap_or(0)
                .saturating_sub(i32::try_from(current).unwrap_or(0));
            let mut scroll = KIND_SCROLL.to_le_bytes().to_vec();
            scroll.extend_from_slice(&VIEWPORT.to_le_bytes());
            scroll.extend_from_slice(&4_u32.to_le_bytes());
            scroll.extend_from_slice(&delta.to_le_bytes());
            apply(session, &scroll);
            assert_eq!(
                session.viewport().scroll().index(),
                Some(index),
                "the selection landed"
            );
        }

        /// Commit the fixture under `index` through the session's own
        /// alloc, bulk slot and `commit_selected_frame`.
        fn commit_fixture(session: &mut crate::session::Session, index: u32, epoch: u32) {
            let mut bytes = Vec::new();
            for sample in FIXTURE {
                bytes.extend_from_slice(&sample.to_le_bytes());
            }
            let len = u32::try_from(bytes.len()).unwrap_or(0);
            let address = session.alloc(len);
            assert_ne!(address, 0, "the slot is free for the commit");
            if let Some(slot) = session.bulk_mut(address) {
                slot.copy_from_slice(&bytes);
            }
            let ticket = session.bulk_ticket();
            let meta = crate::FrameMeta {
                viewport: u32::from(VIEWPORT),
                columns: 3,
                rows: 2,
                generation: 0,
            };
            let committed = session.commit_selected_frame(ticket, len, meta, index, epoch);
            assert!(
                matches!(committed, Ok(())),
                "the fixture commits under the accepted stack: {committed:?}"
            );
        }

        /// Post one query packet through the session's own bulk slot and
        /// return the ticket the adapter consumes it by.
        fn post_packet(session: &mut crate::session::Session, packet: &[u8]) -> u32 {
            let len = u32::try_from(packet.len()).unwrap_or(0);
            let address = session.alloc(len);
            assert_ne!(address, 0, "the slot is free for the packet");
            if let Some(slot) = session.bulk_mut(address) {
                slot.copy_from_slice(packet);
            }
            session.bulk_ticket()
        }

        /// One point record on the wire, 40 bytes: the private header,
        /// the common fields, then column and row.
        fn point_wire(
            request_id: u64,
            epoch: u32,
            frame: u32,
            revision: u64,
            column: u32,
            row: u32,
        ) -> Vec<u8> {
            let mut raw = Vec::new();
            raw.extend_from_slice(&1_u16.to_le_bytes());
            raw.extend_from_slice(&1_u16.to_le_bytes());
            raw.extend_from_slice(&32_u32.to_le_bytes());
            raw.extend_from_slice(&request_id.to_le_bytes());
            raw.extend_from_slice(&epoch.to_le_bytes());
            raw.extend_from_slice(&frame.to_le_bytes());
            raw.extend_from_slice(&revision.to_le_bytes());
            raw.extend_from_slice(&column.to_le_bytes());
            raw.extend_from_slice(&row.to_le_bytes());
            raw
        }

        /// One region record on the wire: the private header, the common
        /// fields, then shape, count and `pairs` f64 coordinates.
        fn region_wire(
            request_id: u64,
            epoch: u32,
            frame: u32,
            revision: u64,
            shape: u32,
            pairs: &[(f64, f64)],
        ) -> Vec<u8> {
            let mut raw = Vec::new();
            raw.extend_from_slice(&2_u16.to_le_bytes());
            raw.extend_from_slice(&1_u16.to_le_bytes());
            let payload = 32_usize.saturating_add(pairs.len().saturating_mul(16));
            raw.extend_from_slice(&u32::try_from(payload).unwrap_or(u32::MAX).to_le_bytes());
            raw.extend_from_slice(&request_id.to_le_bytes());
            raw.extend_from_slice(&epoch.to_le_bytes());
            raw.extend_from_slice(&frame.to_le_bytes());
            raw.extend_from_slice(&revision.to_le_bytes());
            raw.extend_from_slice(&shape.to_le_bytes());
            raw.extend_from_slice(&(u32::try_from(pairs.len()).unwrap_or(u32::MAX)).to_le_bytes());
            for (x, y) in pairs {
                raw.extend_from_slice(&x.to_le_bytes());
                raw.extend_from_slice(&y.to_le_bytes());
            }
            raw
        }

        /// The rectangle over the fixture's first two samples, the plan's
        /// (-0.5,-0.5)..(1.5,0.5), with a real session's epoch so no test
        /// hardcodes the opaque value.
        fn first_two_rectangle_with_epoch(epoch: u32) -> Vec<u8> {
            region_wire(
                REQUEST_ID + 1,
                epoch,
                VISIBLE,
                REVISION,
                1,
                &[(-0.5, -0.5), (1.5, 0.5)],
            )
        }

        /// A little-endian u32 at `at`, absent when out of bounds.
        fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
            let end = at.checked_add(4)?;
            let chunk = bytes.get(at..end)?;
            let mut buf = [0_u8; 4];
            buf.copy_from_slice(chunk);
            Some(u32::from_le_bytes(buf))
        }

        /// The bits of a little-endian f32 at `at`.
        fn f32_bits_at(bytes: &[u8], at: usize) -> Option<u32> {
            let end = at.checked_add(4)?;
            let chunk = bytes.get(at..end)?;
            let mut buf = [0_u8; 4];
            buf.copy_from_slice(chunk);
            Some(u32::from_le_bytes(buf))
        }

        /// The bits of a little-endian f64 at `at`.
        fn f64_bits_at(bytes: &[u8], at: usize) -> Option<u64> {
            let end = at.checked_add(8)?;
            let chunk = bytes.get(at..end)?;
            let mut buf = [0_u8; 8];
            buf.copy_from_slice(chunk);
            Some(u64::from_le_bytes(buf))
        }

        /// The envelope prefix: version, global code, row count.
        fn prefix_of(bytes: &[u8]) -> Option<(u32, u32, u32)> {
            Some((u32_at(bytes, 0)?, u32_at(bytes, 4)?, u32_at(bytes, 8)?))
        }

        /// The bits of every f64 stat of the first region row at `at`,
        /// count, paddingExcluded, area and the twelve stats in wire
        /// order.
        fn assert_region_stats(bytes: &[u8], at: usize) -> Result<(), &'static str> {
            // count u32, paddingExcluded u32.
            if u32_at(bytes, at) != Some(2) {
                return Err("the region count is not 2");
            }
            if u32_at(bytes, at + 4) != Some(0) {
                return Err("paddingExcluded is not 0");
            }
            // areaPx2 f64: the full drawn area, 2.0.
            if f64_bits_at(bytes, at + 8) != Some(2.0_f64.to_bits()) {
                return Err("the region area is not exactly 2.0");
            }
            // mean/sd/min/max for r, g, b in that order, each exact.
            let expected: [f64; 12] = [
                15.0, 5.0, 10.0, 20.0, 30.0, 10.0, 20.0, 40.0, 148.25, 151.75, -3.5, 300.0,
            ];
            for (index, want) in expected.iter().enumerate() {
                let offset = at + 16 + index * 8;
                if f64_bits_at(bytes, offset) != Some(want.to_bits()) {
                    return Err("a region statistic is not the exact expected f64 bits");
                }
            }
            Ok(())
        }

        /// The committed frame answers an exact point and the exact
        /// rectangle ROI through the adapter: the >255 and below-0 raw
        /// samples are unchanged, the statistics are the plan's own
        /// numbers, and the reply walks as two rows.
        #[test]
        fn the_committed_frame_answers_exact_rgb_and_region() -> Result<(), &'static str> {
            let (mut session, epoch) = committed_video_session();
            let mut packet = point_wire(REQUEST_ID, epoch, VISIBLE, REVISION, 1, 0);
            packet.extend_from_slice(&first_two_rectangle_with_epoch(epoch));
            let ticket = post_packet(&mut session, &packet);
            let intent = Cell::new(7_u64);
            let bytes = video_query_readback(
                &mut session,
                VideoQuerySource::Epoch(epoch),
                &intent,
                ticket,
                u32::try_from(packet.len()).unwrap_or(0),
            );
            // The envelope: version 1, global 0, two rows.
            let (version, global, count) = prefix_of(&bytes).ok_or("the prefix is missing")?;
            if version != 1 || global != 0 || count != 2 {
                return Err("the success envelope is not version 1, global 0, two rows");
            }
            // The point row starts at 12: header, common, then column,
            // row and the exact raw RGB bits 20/40/-3.5.
            let at = 12_usize;
            if u32_at(&bytes, at + 4) != Some(52) {
                return Err("the point row's payload is not 52");
            }
            if u32_at(&bytes, at + 16) != Some(1) {
                return Err("the point row is not ok");
            }
            if u32_at(&bytes, at + 40) != Some(1) || u32_at(&bytes, at + 44) != Some(0) {
                return Err("the point row does not echo column 1, row 0");
            }
            for (index, want) in [20.0_f32, 40.0, -3.5].iter().enumerate() {
                if f32_bits_at(&bytes, at + 48 + index * 4) != Some(want.to_bits()) {
                    return Err("a raw rgb sample is not the exact expected f32 bits");
                }
            }
            // The region row follows at 12 + 60.
            let at = 12_usize + 60;
            if u32_at(&bytes, at + 4) != Some(144) {
                return Err("the region row's payload is not 144");
            }
            if u32_at(&bytes, at + 16) != Some(1) {
                return Err("the region row is not ok");
            }
            assert_region_stats(&bytes, at + 40)?;
            if bytes.len() != 12 + 60 + 152 {
                return Err("the readback is not exactly 224 bytes");
            }
            Ok(())
        }

        /// After a scroll away from the committed frame, neither the new
        /// index nor the retained old one answers: both refuse 21, and
        /// nothing decodes, shows or restores. A commit at the new index
        /// then answers.
        #[test]
        fn a_scrolled_away_selection_is_unavailable_until_recommitted() -> Result<(), &'static str>
        {
            let (mut session, epoch) = committed_video_session();
            scroll_to(&mut session, LATER);
            // The old index is no longer the selection, so it cannot
            // answer from the retained samples.
            let packet = point_wire(REQUEST_ID, epoch, VISIBLE, REVISION, 1, 0);
            let ticket = post_packet(&mut session, &packet);
            let intent = Cell::new(7_u64);
            let bytes = video_query_readback(
                &mut session,
                VideoQuerySource::Epoch(epoch),
                &intent,
                ticket,
                u32::try_from(packet.len()).unwrap_or(0),
            );
            let (version, _global, count) = prefix_of(&bytes).ok_or("the prefix is missing")?;
            if version != 1 || count != 1 {
                return Err("the refused envelope is not version 1 with one row");
            }
            if u32_at(&bytes, 12 + 16) != Some(0) || u32_at(&bytes, 12 + 20) != Some(21) {
                return Err("the retained index does not refuse 21");
            }
            // The new index is selected but nothing is committed there.
            let packet = point_wire(REQUEST_ID, epoch, LATER, REVISION, 1, 0);
            let ticket = post_packet(&mut session, &packet);
            let bytes = video_query_readback(
                &mut session,
                VideoQuerySource::Epoch(epoch),
                &intent,
                ticket,
                u32::try_from(packet.len()).unwrap_or(0),
            );
            if u32_at(&bytes, 12 + 20) != Some(21) {
                return Err("the uncommitted new index does not refuse 21");
            }
            // A commit at the new index qualifies it.
            commit_fixture(&mut session, LATER, epoch);
            let packet = point_wire(REQUEST_ID, epoch, LATER, REVISION, 1, 0);
            let ticket = post_packet(&mut session, &packet);
            let bytes = video_query_readback(
                &mut session,
                VideoQuerySource::Epoch(epoch),
                &intent,
                ticket,
                u32::try_from(packet.len()).unwrap_or(0),
            );
            if u32_at(&bytes, 12 + 16) != Some(1) {
                return Err("the recommitted index does not answer");
            }
            Ok(())
        }

        /// A MONOCHROME2 video's readValue and regionStatistics are
        /// refused by name, slice D: the engine is three-channel only, so
        /// a one-sample commit refuses both query kinds per row with
        /// [`VideoRefusal::QueryUnavailable`]'s own stable code, read
        /// through the catalogue and never a literal. The commit is the
        /// real one the glue's mono landing writes, through the mpeg2
        /// build's own two decode-and-land steps.
        #[test]
        #[cfg(feature = "mpeg2-worker")]
        fn a_monochrome2_video_refuses_both_query_kinds_as_query_unavailable()
        -> Result<(), &'static str> {
            use super::{
                Buffers, MPEG2_MP_ML, VideoRefusal, VideoSource, decode_and_land,
                monochrome2_declarations, mpeg2_stream,
            };
            let mut source = match VideoSource::open_with_declarations(
                mpeg2_stream(),
                MPEG2_MP_ML,
                8,
                Some(monochrome2_declarations()),
            ) {
                Ok(source) => source,
                Err(refusal) => {
                    unreachable!("the mono open admits one sample per pixel: {refusal}")
                }
            };
            let samples = source.table().samples().len();
            let mut session = match crate::session::Session::open_video(VIEWPORT) {
                Ok(session) => session,
                Err(_) => unreachable!("the video owner opens"),
            };
            let epoch = match configure_stack_of(&mut session, samples) {
                Ok(epoch) => epoch,
                Err(error) => unreachable!("the stack installs: {error:?}"),
            };
            scroll_to(&mut session, 0);
            let mut buffers = Buffers::default();
            assert_eq!(
                decode_and_land(&mut source, &mut session, &mut buffers, 0, epoch),
                Ok(()),
                "the mono landing commits the Y plane"
            );
            let unavailable = VideoRefusal::QueryUnavailable.code();
            let intent = Cell::new(7_u64);
            // readValue: one point record on the committed mono frame.
            let packet = point_wire(REQUEST_ID, epoch, 0, REVISION, 1, 0);
            let ticket = post_packet(&mut session, &packet);
            let bytes = video_query_readback(
                &mut session,
                VideoQuerySource::Epoch(epoch),
                &intent,
                ticket,
                u32::try_from(packet.len()).unwrap_or(0),
            );
            let (version, global, count) = prefix_of(&bytes).ok_or("the prefix is missing")?;
            if version != 1 || global != 0 || count != 1 {
                return Err("the point refusal is one row behind a global 0");
            }
            if u32_at(&bytes, 12 + 16) != Some(0) || u32_at(&bytes, 12 + 20) != Some(unavailable) {
                return Err("readValue is not refused by the QueryUnavailable code");
            }
            // regionStatistics: one rectangle record on the same frame.
            let packet = region_wire(
                REQUEST_ID + 1,
                epoch,
                0,
                REVISION,
                1,
                &[(-0.5, -0.5), (1.5, 0.5)],
            );
            let ticket = post_packet(&mut session, &packet);
            let bytes = video_query_readback(
                &mut session,
                VideoQuerySource::Epoch(epoch),
                &intent,
                ticket,
                u32::try_from(packet.len()).unwrap_or(0),
            );
            let (_version, global, count) = prefix_of(&bytes).ok_or("the prefix is missing")?;
            if global != 0 || count != 1 {
                return Err("the region refusal is one row behind a global 0");
            }
            if u32_at(&bytes, 12 + 16) != Some(0) || u32_at(&bytes, 12 + 20) != Some(unavailable) {
                return Err("regionStatistics is not refused by the QueryUnavailable code");
            }
            Ok(())
        }

        /// A stale epoch refuses 16 and an absent source refuses 17 per
        /// row, both without consuming anything beyond the query's own
        /// ticket and without touching the intent.
        #[test]
        fn a_stale_epoch_refuses_16_and_an_absent_source_17() -> Result<(), &'static str> {
            let (mut session, epoch) = committed_video_session();
            let intent = Cell::new(7_u64);
            // The stale epoch: the record names an epoch the source does
            // not carry.
            let packet = point_wire(REQUEST_ID, epoch.wrapping_add(1), VISIBLE, REVISION, 1, 0);
            let ticket = post_packet(&mut session, &packet);
            let bytes = video_query_readback(
                &mut session,
                VideoQuerySource::Epoch(epoch),
                &intent,
                ticket,
                u32::try_from(packet.len()).unwrap_or(0),
            );
            if u32_at(&bytes, 12 + 20) != Some(16) {
                return Err("the stale epoch does not refuse 16");
            }
            // The absent source: the body is the same, only the resolved
            // source state differs.
            let packet = point_wire(REQUEST_ID, epoch, VISIBLE, REVISION, 1, 0);
            let ticket = post_packet(&mut session, &packet);
            let bytes = video_query_readback(
                &mut session,
                VideoQuerySource::Absent,
                &intent,
                ticket,
                u32::try_from(packet.len()).unwrap_or(0),
            );
            if u32_at(&bytes, 12 + 20) != Some(17) {
                return Err("the absent source does not refuse 17");
            }
            if intent.get() != 7 {
                return Err("the intent moved on a refused query");
            }
            Ok(())
        }

        /// A foreign ticket keeps its owner's slot and refuses 13; the
        /// correct ticket then succeeds and consumes its own packet once;
        /// a repeat of the same ticket refuses 13 again.
        #[test]
        fn foreign_reused_and_correct_tickets_behave_by_the_bulk_discipline()
        -> Result<(), &'static str> {
            let (mut session, epoch) = committed_video_session();
            let intent = Cell::new(7_u64);
            let packet = point_wire(REQUEST_ID, epoch, VISIBLE, REVISION, 1, 0);
            let ticket = post_packet(&mut session, &packet);
            // The foreign ticket: not current, nothing consumed.
            let bytes = video_query_readback(
                &mut session,
                VideoQuerySource::Epoch(epoch),
                &intent,
                ticket.wrapping_add(11),
                u32::try_from(packet.len()).unwrap_or(0),
            );
            let (_version, global, count) = prefix_of(&bytes).ok_or("the prefix is missing")?;
            if global != 13 || count != 0 || bytes.len() != 12 {
                return Err("the foreign ticket is not the global prefix 13 with no rows");
            }
            if session.bulk_ticket() != ticket {
                return Err("the foreign ticket disturbed the slot");
            }
            // The correct ticket succeeds and consumes the packet.
            let bytes = video_query_readback(
                &mut session,
                VideoQuerySource::Epoch(epoch),
                &intent,
                ticket,
                u32::try_from(packet.len()).unwrap_or(0),
            );
            if u32_at(&bytes, 12 + 16) != Some(1) {
                return Err("the correct ticket did not answer");
            }
            // The repeat: the ticket is gone, so it refuses 13 again.
            let bytes = video_query_readback(
                &mut session,
                VideoQuerySource::Epoch(epoch),
                &intent,
                ticket,
                u32::try_from(packet.len()).unwrap_or(0),
            );
            let (_version, global, count) = prefix_of(&bytes).ok_or("the prefix is missing")?;
            if global != 13 || count != 0 {
                return Err("the repeated ticket is not the global prefix 13");
            }
            if intent.get() != 7 {
                return Err("the intent moved on a ticket refusal");
            }
            Ok(())
        }

        /// An owned ticket whose declared length disagrees consumes its
        /// own slot when it refuses, and the last accepted source stands.
        #[test]
        fn an_owned_length_mismatch_consumes_its_own_slot() -> Result<(), &'static str> {
            let (mut session, epoch) = committed_video_session();
            let intent = Cell::new(7_u64);
            let packet = point_wire(REQUEST_ID, epoch, VISIBLE, REVISION, 1, 0);
            let ticket = post_packet(&mut session, &packet);
            let before_samples: Vec<u32> = session
                .stored_samples()
                .iter()
                .map(|s| s.0.to_bits())
                .collect();
            let bytes = video_query_readback(
                &mut session,
                VideoQuerySource::Epoch(epoch),
                &intent,
                ticket,
                u32::try_from(packet.len()).unwrap_or(0) + 1,
            );
            let (_version, global, count) = prefix_of(&bytes).ok_or("the prefix is missing")?;
            if global != 13 || count != 0 {
                return Err("the length mismatch is not the global prefix 13");
            }
            if session.take_bulk(ticket).is_some() {
                return Err("the mismatched packet's own slot was not consumed");
            }
            if session
                .stored_samples()
                .iter()
                .map(|s| s.0.to_bits())
                .ne(before_samples.iter().copied())
            {
                return Err("the committed samples moved on a length refusal");
            }
            if session.last_meta().is_none() {
                return Err("the last metadata moved on a length refusal");
            }
            Ok(())
        }

        /// A malformed packet refuses the global 22 with no rows, keeps
        /// the source, and the intent never moves: a query never claims
        /// and never retires a pending candidate, valid, malformed or
        /// refused.
        #[test]
        fn open_intent_is_never_moved_by_valid_malformed_or_refused_queries()
        -> Result<(), &'static str> {
            let (mut session, epoch) = committed_video_session();
            let intent = Cell::new(7_u64);
            // Valid.
            let packet = point_wire(REQUEST_ID, epoch, VISIBLE, REVISION, 1, 0);
            let ticket = post_packet(&mut session, &packet);
            let _ = video_query_readback(
                &mut session,
                VideoQuerySource::Epoch(epoch),
                &intent,
                ticket,
                u32::try_from(packet.len()).unwrap_or(0),
            );
            if intent.get() != 7 {
                return Err("the intent moved on a valid query");
            }
            // Malformed: a complete header declaring more payload than
            // the bytes carry.
            let mut truncated = point_wire(REQUEST_ID, epoch, VISIBLE, REVISION, 1, 0);
            truncated.truncate(20);
            let ticket = post_packet(&mut session, &truncated);
            let bytes = video_query_readback(
                &mut session,
                VideoQuerySource::Epoch(epoch),
                &intent,
                ticket,
                u32::try_from(truncated.len()).unwrap_or(0),
            );
            let (_version, global, count) = prefix_of(&bytes).ok_or("the prefix is missing")?;
            if global != 22 || count != 0 {
                return Err("the malformed packet is not the global 22 with no rows");
            }
            if intent.get() != 7 {
                return Err("the intent moved on a malformed query");
            }
            // Refused: a well-formed packet the source state refuses.
            let packet = point_wire(REQUEST_ID, epoch.wrapping_add(3), VISIBLE, REVISION, 1, 0);
            let ticket = post_packet(&mut session, &packet);
            let bytes = video_query_readback(
                &mut session,
                VideoQuerySource::Epoch(epoch),
                &intent,
                ticket,
                u32::try_from(packet.len()).unwrap_or(0),
            );
            if u32_at(&bytes, 12 + 20) != Some(16) {
                return Err("the refused query does not refuse 16");
            }
            if intent.get() != 7 {
                return Err("the intent moved on a refused query");
            }
            Ok(())
        }

        /// Window and invert change nothing the query reads, and the
        /// query changes nothing a real window and invert set. A real
        /// kind 7 SetWindow and kind 9 SetInvert go through the command
        /// path; the test asserts the presentation actually changed, then
        /// the raw RGB triple is the exact same f32 bits. The ring is
        /// judged against a PAIRED identical session that runs the same
        /// setup with no query, because `copy_ring` drains what it copies,
        /// so only the paired control can tell a query's own drain from
        /// the drain every copy makes.
        #[test]
        fn window_and_invert_leave_the_raw_rgb_and_every_state_unchanged()
        -> Result<(), &'static str> {
            let (mut session, epoch) = committed_video_session();
            // A real SetWindow, kind 7, payload 17: centre f64, width
            // f64, the LINEAR function byte. Its effect is asserted, not
            // assumed, because the query must read raw samples whatever
            // the window does.
            let mut window = KIND_SET_WINDOW.to_le_bytes().to_vec();
            window.extend_from_slice(&VIEWPORT.to_le_bytes());
            window.extend_from_slice(&17_u32.to_le_bytes());
            window.extend_from_slice(&100.0_f64.to_le_bytes());
            window.extend_from_slice(&600.0_f64.to_le_bytes());
            window.push(VOI_FUNCTION_LINEAR);
            apply(&mut session, &window);
            // A real SetInvert, kind 9, payload 1.
            let mut invert = KIND_SET_INVERT.to_le_bytes().to_vec();
            invert.extend_from_slice(&VIEWPORT.to_le_bytes());
            invert.extend_from_slice(&1_u32.to_le_bytes());
            invert.push(1);
            apply(&mut session, &invert);
            // The presentation actually changed: the selected window is
            // centre 100, width 600, and the invert flag is set. The
            // comparison is by exact f32 bits, the same bit discipline
            // every other fixture assertion here keeps.
            let presentation = session.viewport().presentation();
            let (centre, width) = presentation
                .chain()
                .voi()
                .window()
                .map(|(centre, width, _)| (centre, width))
                .unwrap_or((0.0, 0.0));
            if centre.to_bits() != 100.0_f32.to_bits() || width.to_bits() != 600.0_f32.to_bits() {
                return Err("the window command did not set centre 100, width 600");
            }
            if !presentation.explicit_inverse() {
                return Err("the invert command did not set the invert");
            }
            // The state a query must not disturb, captured once.
            let samples_before: Vec<u32> = session
                .stored_samples()
                .iter()
                .map(|s| s.0.to_bits())
                .collect();
            let frame_before = session.last_frame().to_vec();
            let meta_before = session.last_meta();
            let pressure_before = session.frame_cache_pressure();
            // The paired control: an identical session, same setup, same
            // window and invert, NO query. Its ring, copied with the same
            // sized buffer, is what the queried session's ring must equal
            // after its own copy.
            let (mut control, _control_epoch) = committed_video_session();
            apply(&mut control, &window);
            apply(&mut control, &invert);
            let ring_capacity = 4096_usize;
            let mut control_ring = vec![0_u8; ring_capacity];
            let copied_control = control.copy_ring(&mut control_ring);
            control_ring.truncate(copied_control);
            // The query itself.
            let packet = point_wire(REQUEST_ID, epoch, VISIBLE, REVISION, 1, 0);
            let ticket = post_packet(&mut session, &packet);
            let bytes = video_query_readback(
                &mut session,
                VideoQuerySource::Epoch(epoch),
                &Cell::new(7_u64),
                ticket,
                u32::try_from(packet.len()).unwrap_or(0),
            );
            if u32_at(&bytes, 12 + 16) != Some(1) {
                return Err("the windowed and inverted frame does not answer");
            }
            for (index, want) in [20.0_f32, 40.0, -3.5].iter().enumerate() {
                if f32_bits_at(&bytes, 12 + 48 + index * 4) != Some(want.to_bits()) {
                    return Err("the windowed rgb sample is not the raw f32 bits");
                }
            }
            if session
                .stored_samples()
                .iter()
                .map(|s| s.0.to_bits())
                .ne(samples_before.iter().copied())
            {
                return Err("the stored samples moved");
            }
            if session.last_frame() != frame_before {
                return Err("the last frame bytes moved");
            }
            if session.last_meta() != meta_before {
                return Err("the last metadata moved");
            }
            if session.frame_cache_pressure() != pressure_before {
                return Err("the frame cache moved during a query");
            }
            // The queried session's pending ring, copied the same way, is
            // exactly the control's: the query drained no event of its
            // own and changed no pending history.
            let mut ring_after = vec![0_u8; ring_capacity];
            let copied_after = session.copy_ring(&mut ring_after);
            ring_after.truncate(copied_after);
            if ring_after != control_ring {
                return Err("the queried ring is not the paired control's ring");
            }
            Ok(())
        }

        /// A busy source refuses the global 14 before any ticket is
        /// consumed: the slot stays, the intent stays, and the call
        /// returns instead of panicking a borrow.
        #[test]
        fn a_busy_source_refuses_14_and_keeps_every_slot() -> Result<(), &'static str> {
            let (mut session, epoch) = committed_video_session();
            let intent = Cell::new(7_u64);
            let packet = point_wire(REQUEST_ID, epoch, VISIBLE, REVISION, 1, 0);
            let ticket = post_packet(&mut session, &packet);
            let bytes = video_query_readback(
                &mut session,
                VideoQuerySource::Busy,
                &intent,
                ticket,
                u32::try_from(packet.len()).unwrap_or(0),
            );
            let (_version, global, count) = prefix_of(&bytes).ok_or("the prefix is missing")?;
            if global != 14 || count != 0 || bytes.len() != 12 {
                return Err("the busy source is not the global prefix 14 with no rows");
            }
            if session.bulk_ticket() != ticket {
                return Err("the busy refusal consumed the slot");
            }
            if intent.get() != 7 {
                return Err("the intent moved on a busy refusal");
            }
            // The same ticket still answers once the busy state clears.
            let bytes = video_query_readback(
                &mut session,
                VideoQuerySource::Epoch(epoch),
                &intent,
                ticket,
                u32::try_from(packet.len()).unwrap_or(0),
            );
            if u32_at(&bytes, 12 + 16) != Some(1) {
                return Err("the ticket did not survive the busy refusal");
            }
            Ok(())
        }

        /// The cross-row region and point pair through the adapter: the
        /// rectangle over the second row's columns selects flat samples
        /// of the bottom row only, so a row-stride or membership defect
        /// cannot hide behind the first-row rectangle result.
        #[test]
        fn a_second_row_rectangle_selects_only_the_bottom_row() -> Result<(), &'static str> {
            let (mut session, epoch) = committed_video_session();
            // Rectangle (1.5,-0.5)..(2.5,1.5) covers centres (2,0) and
            // (2,1): the review's own cross-row control.
            let packet = region_wire(
                REQUEST_ID,
                epoch,
                VISIBLE,
                REVISION,
                1,
                &[(1.5, -0.5), (2.5, 1.5)],
            );
            let ticket = post_packet(&mut session, &packet);
            let bytes = video_query_readback(
                &mut session,
                VideoQuerySource::Epoch(epoch),
                &Cell::new(7_u64),
                ticket,
                u32::try_from(packet.len()).unwrap_or(0),
            );
            if u32_at(&bytes, 12 + 16) != Some(1) {
                return Err("the cross-row rectangle does not answer");
            }
            if u32_at(&bytes, 12 + 40) != Some(2) {
                return Err("the cross-row rectangle does not select two centres");
            }
            if f64_bits_at(&bytes, 12 + 48) != Some(2.0_f64.to_bits()) {
                return Err("the cross-row rectangle's area is not exactly 2.0");
            }
            // The selected columns are 2 of both rows: R 30/60, G 60/120,
            // B 9/18. Means 45/90/13.5, deviations 15/30/4.5.
            let expected: [f64; 12] = [
                45.0, 15.0, 30.0, 60.0, 90.0, 30.0, 60.0, 120.0, 13.5, 4.5, 9.0, 18.0,
            ];
            for (index, want) in expected.iter().enumerate() {
                if f64_bits_at(&bytes, 12 + 56 + index * 8) != Some(want.to_bits()) {
                    return Err("a cross-row statistic is not the exact expected f64 bits");
                }
            }
            Ok(())
        }

        /// The same 3 by 2 extent as [`FIXTURE`], every sample an exact `u16`
        /// in 0 to 255, so the same frame admits the compact commit and the
        /// point answer's raw triples are unchanged integers.
        const U16_FIXTURE: [u16; 18] = [
            10, 20, 30, 20, 40, 50, 30, 60, 9, 40, 80, 12, 50, 100, 15, 60, 120, 18,
        ];

        /// Commit one 3 by 2 wire under `index`: the `f32` form through
        /// `commit_selected_frame`, the compact form through
        /// `commit_cached_frame_u16`.
        fn commit_fixture_wire(
            session: &mut crate::session::Session,
            bytes: &[u8],
            index: u32,
            epoch: u32,
            compact: bool,
            content: u64,
        ) {
            let len = u32::try_from(bytes.len()).unwrap_or(0);
            let address = session.alloc(len);
            assert_ne!(address, 0, "the slot is free for the commit");
            if let Some(slot) = session.bulk_mut(address) {
                slot.copy_from_slice(bytes);
            }
            let ticket = session.bulk_ticket();
            let meta = crate::FrameMeta {
                viewport: u32::from(VIEWPORT),
                columns: 3,
                rows: 2,
                generation: 0,
            };
            let committed = if compact {
                session.commit_cached_frame_u16(ticket, len, meta, index, epoch, content)
            } else {
                session.commit_selected_frame(ticket, len, meta, index, epoch)
            };
            assert_eq!(
                committed,
                Ok(()),
                "the fixture commits under the accepted stack"
            );
        }

        /// A cold u16 commit answers the point query exactly as the f32 commit
        /// of the same values does.
        ///
        /// The adapter's context borrows `Session::stored_samples`, so the
        /// compact handle is materialized on this path. The whole readback is
        /// compared, the echoed identity and the raw RGB bits included, and
        /// the answer is the fixture's own triple at column 1, row 0.
        #[test]
        fn a_cold_u16_commit_answers_the_point_query_as_the_f32_commit() -> Result<(), &'static str>
        {
            let mut answers: Vec<Vec<u8>> = Vec::new();
            for compact in [false, true] {
                let mut session = match crate::session::Session::open_video(VIEWPORT) {
                    Ok(session) => session,
                    Err(_) => unreachable!("the video owner opens"),
                };
                assert!(session.bind_cpu(1.0, 1.0, 1.0).is_ok());
                assert_eq!(session.set_frame_budget(1 << 20), 1);
                let epoch = match configure_stack_of(&mut session, 6) {
                    Ok(epoch) => epoch,
                    Err(error) => unreachable!("the stack installs: {error:?}"),
                };
                scroll_to(&mut session, VISIBLE);
                let mut wire = Vec::new();
                for word in U16_FIXTURE {
                    if compact {
                        wire.extend_from_slice(&word.to_le_bytes());
                    } else {
                        wire.extend_from_slice(&f32::from(word).to_le_bytes());
                    }
                }
                let content = if compact { 0xb2 } else { 0xa1 };
                commit_fixture_wire(&mut session, &wire, VISIBLE, epoch, compact, content);
                let packet = point_wire(REQUEST_ID, epoch, VISIBLE, REVISION, 1, 0);
                let ticket = post_packet(&mut session, &packet);
                answers.push(video_query_readback(
                    &mut session,
                    VideoQuerySource::Epoch(epoch),
                    &Cell::new(7_u64),
                    ticket,
                    u32::try_from(packet.len()).unwrap_or(0),
                ));
            }
            let (f32_bytes, u16_bytes) = match answers.as_slice() {
                [first, second] => (first, second),
                _ => return Err("both arms answer"),
            };
            if f32_bytes != u16_bytes {
                return Err("the compact commit's point answer is not the f32 commit's");
            }
            let at = 12_usize;
            if u32_at(f32_bytes, at + 16) != Some(1) {
                return Err("the point row is not ok");
            }
            for (index, want) in [20.0_f32, 40.0, 50.0].iter().enumerate() {
                if f32_bits_at(f32_bytes, at + 48 + index * 4) != Some(want.to_bits()) {
                    return Err("a raw rgb sample is not the exact expected f32 bits");
                }
            }
            Ok(())
        }
    }
}

#[cfg(test)]
mod folder_producer_tests {
    use super::*;

    #[test]
    fn folder_show_settlements_own_their_acceptance_code_and_escaped_sentence() {
        assert_eq!(
            folder_show_outcome(Ok(())),
            br#"{"accepted":true,"code":0}"#
        );
        assert_eq!(folder_show_outcome(Err(VideoRefusal::Format)),
            br#"{"accepted":false,"code":7,"error":"the decoder produced a pixel format outside I420, NV12 and I420P10, which this build converts"}"#);
        let own = folder_show_outcome(Err(VideoRefusal::Decoder(
            "quote\" slash\\\nline".to_owned(),
        )));
        let newer = folder_show_outcome(Err(VideoRefusal::Superseded));
        assert_eq!(
            own,
            br#"{"accepted":false,"code":9,"error":"the video decoder failed: quote\" slash\\\u000aline"}"#
        );
        assert!(newer.starts_with(br#"{"accepted":false,"code":16,"error":"#));
    }

    #[test]
    fn folder_reservation_requires_one_of_nine_slots_and_a_safe_positive_issue() {
        for issue in [
            0.0,
            -1.0,
            1.5,
            f64::NAN,
            f64::INFINITY,
            9_007_199_254_740_992.0,
        ] {
            assert_eq!(FolderShow::new(0, issue), Err(VideoRefusal::Format));
        }
        assert_eq!(FolderShow::new(9, 1.0), Err(VideoRefusal::Format));
        assert_eq!(
            FolderShow::new(8, 9_007_199_254_740_991.0),
            Ok(FolderShow {
                slot: 8,
                issue: 9_007_199_254_740_991
            })
        );
    }

    #[test]
    fn folder_envelope_is_exact_little_endian_for_all_three_tight_formats()
    -> Result<(), VideoRefusal> {
        for (format, wire, payload, depth) in [
            (PlaneFormat::I420, 1_u32, 12, 8),
            (PlaneFormat::Nv12, 2, 12, 8),
            (PlaneFormat::I420P10, 3, 24, 10),
        ] {
            let layout = FolderCopyLayout::new(format, 4, 2, payload, depth, (4, 2))?;
            assert_eq!(layout.total, 48 + payload);
            let header = layout.header(
                FolderShow::new(8, 4_294_967_297.0)?,
                0x1234_5678,
                0x90ab_cdef,
            );
            let expected: Vec<u8> = [
                0x3146_564f_u32,
                1,
                1,
                1,
                8,
                0x1234_5678,
                wire,
                4,
                2,
                payload,
                0x90ab_cdef,
                0,
            ]
            .into_iter()
            .flat_map(u32::to_le_bytes)
            .collect();
            assert_eq!(header.as_slice(), expected.as_slice());
        }
        Ok(())
    }

    #[test]
    fn folder_strict_layout_refuses_padding_odd_grid_wrong_source_and_depth() {
        for (columns, rows, size, visible) in [
            (0, 2, 0, (0, 2)),
            (3, 2, 8, (3, 2)),
            (4, 3, 16, (4, 3)),
            (4, 2, 13, (4, 2)),
            (4, 2, 11, (4, 2)),
            (4, 2, 12, (2, 4)),
            (65_538, 2, 196_614, (65_538, 2)),
        ] {
            assert!(matches!(
                FolderCopyLayout::new(PlaneFormat::I420, columns, rows, size, 8, visible),
                Err(VideoRefusal::Format)
            ));
        }
        assert!(matches!(
            FolderCopyLayout::new(PlaneFormat::I420P10, 4, 2, 24, 8, (4, 2)),
            Err(VideoRefusal::BitsStored {
                bits_stored: 8,
                depth: 10
            })
        ));
        assert!(matches!(
            FolderCopyLayout::new(PlaneFormat::Nv12, 4, 2, 12, 10, (4, 2)),
            Err(VideoRefusal::BitsStored {
                bits_stored: 10,
                depth: 8
            })
        ));
        assert!(matches!(
            FolderCopyLayout::new(
                PlaneFormat::I420P10,
                4096,
                4096,
                50_331_648,
                10,
                (4096, 4096)
            ),
            Err(VideoRefusal::CodedSize)
        ));
    }

    #[test]
    fn a_native_cache_miss_for_an_emitted_index_replans_real_production() -> Result<(), VideoRefusal>
    {
        let bytes = include_bytes!("../../ocelli-codec/tests/fixtures/video/identity/identity.mp4");
        let mut source = VideoSource::open(bytes.to_vec(), "1.2.840.10008.1.2.4.102", 8)?;
        let first = source.plan(0)?;
        source.note_fed(first);
        source.note_output(0);
        let repeat = source.plan(0)?;
        assert!(
            repeat.reset,
            "the closed frame must be produced again for a native miss"
        );
        assert!(repeat.from_decode_index <= repeat.through_decode_index);
        Ok(())
    }
}
