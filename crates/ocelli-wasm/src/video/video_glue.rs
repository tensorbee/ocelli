//! The web-sys glue of the video source, compiled only for wasm32 and the
//! `video-worker` feature, AC21's third module.
//!
//! The pure decisions are [`super::VideoSource`]'s, [`super::queue`]'s,
//! [`super::on_output`]'s, [`super::Waits`]' and [`super::land_frame`]'s.
//! This module names the browser types, and only here. `wasm-bindgen` stays
//! in this crate, HLD section 3, and neither the render worker nor the
//! decode worker compiles this module, because the bridge lives in the video
//! worker only, AC21.
//!
//! The D-32 bound is the copy in [`copy_frame`], R7. `copyTo` is
//! asynchronous, so it writes into a transient `ArrayBuffer` this worker
//! owns, never a view of wasm memory, which would have to live across the
//! await and which a memory growth detaches. The frame closes when its own
//! copy settles, R8. Immediately after the await, with no await between,
//! the buffer is copied into the core's bulk slot by js-sys's
//! `Uint8Array::copy_to`, which builds its view of wasm memory
//! synchronously and drops it, so the slot is held only inside that
//! synchronous stretch, D1. No view of wasm memory is held across an
//! await. The shell side of the same channel is
//! `packages/core/src/bulk.ts`.
//!
//! Each outstanding show holds its own outcome under its generation in a
//! [`super::Waits`], so a second concurrent show or a release settles the
//! first with its own named refusal instead of dropping its promise, D4.
//! The feed is driven by the decoder's outputs and never by its dequeue
//! event, D3: a plan queues exactly the span after which the modelled
//! decoder emits the target, and the show waits for that output.

use js_sys::{Array, ArrayBuffer, Function, Promise, Reflect, Uint8Array};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use wasm_bindgen::{JsCast, JsValue, closure::Closure};
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{
    EncodedVideoChunkInit, EncodedVideoChunkType, VideoDecoder, VideoDecoderConfig,
    VideoDecoderInit, VideoDecoderSupport, VideoFrame, VideoPixelFormat,
};

#[cfg(feature = "mpeg2-worker")]
use super::land_planes;
use super::{
    BACKSTOP_CEILING_MULTIPLE, BACKSTOP_FLOOR_MS, BackstopClock, BackstopDecision, Buffers, Chunk,
    ChunkType, DecodeTarget, DecoderConfig, FlushMoment, FlushVerdict, FolderCopyLayout,
    FolderShow, FrameGeometry, Landing, OutputAction, Plan, PlaneFormat, VideoRefusal, VideoSource,
    Waits, configure_stack_of, copy_extent, decoder_sentence, land_frame, owned_input_of_kind,
    plane_format, queue,
};
use crate::session::bind::with_session;
#[cfg(feature = "mpeg2-worker")]
use ocelli_codec::video::{VideoCodec, codec_for_transfer_syntax};
#[cfg(feature = "mpeg2-worker")]
use ocelli_pixel::video_plane_layout;

/// The accepted source epoch of one open, shared between the session and
/// the decoder callbacks bound to it. Each open creates its own, so a
/// callback of an obsolete decoder reads its own epoch, never the
/// replacement's, D2.
type Epoch = Rc<Cell<u32>>;

/// Bound to one candidate and installed only with that accepted source.
#[derive(Clone)]
enum Destination {
    Library,
    Folder(Function),
}

#[derive(Clone)]
struct FolderCopy {
    upload: Function,
    show: FolderShow,
    bits_stored: u16,
    visible: (usize, usize),
}

/// Who produces one open video's frames, 1b step 3. MPEG-2 has no
/// WebCodecs entry, so its frames come from the Rust session inside this
/// wasm instance and the open installs no decoder object at all, while
/// every other codec keeps the browser decoder and its callbacks. The
/// plain video build never constructs the Rust variant, so its compiled
/// behaviour is the one it shipped.
#[cfg(feature = "mpeg2-worker")]
enum Producer {
    WebCodecs {
        decoder: VideoDecoder,
        /// The callbacks, kept alive beside the decoder that owns them.
        _output: Closure<dyn FnMut(VideoFrame)>,
        _error: Closure<dyn FnMut(JsValue)>,
    },
    Rust,
}

#[cfg(feature = "mpeg2-worker")]
impl Producer {
    /// Close the WebCodecs decoder. The Rust producer has none, 1b step 3,
    /// so its close is nothing and returns the same `Result` shape the
    /// decoder's own close has, so the call sites read the same in both
    /// builds.
    fn close(&mut self) -> Result<(), JsValue> {
        if let Self::WebCodecs { decoder, .. } = self {
            return decoder.close();
        }
        Ok(())
    }

    /// The WebCodecs decoder, `None` for the Rust producer, which no
    /// queue, flush or backstop ever reaches, 1b step 4.
    fn webcodecs(&mut self) -> Option<&mut VideoDecoder> {
        match self {
            Self::WebCodecs { decoder, .. } => Some(decoder),
            Self::Rust => None,
        }
    }

    /// The WebCodecs decode queue's size. The Rust producer decodes
    /// synchronously and queues nothing, so its queue is always empty.
    fn decode_queue_size(&self) -> u32 {
        match self {
            Self::WebCodecs { decoder, .. } => decoder.decode_queue_size(),
            Self::Rust => 0,
        }
    }
}

/// One open video of one worker. One decoder per open stream, D5.
struct VideoSession {
    source: VideoSource,
    destination: Destination,
    folder_show: Option<FolderShow>,
    #[cfg(not(feature = "mpeg2-worker"))]
    decoder: VideoDecoder,
    /// The callbacks, kept alive beside the decoder that owns them.
    #[cfg(not(feature = "mpeg2-worker"))]
    _output: Closure<dyn FnMut(VideoFrame)>,
    #[cfg(not(feature = "mpeg2-worker"))]
    _error: Closure<dyn FnMut(JsValue)>,
    #[cfg(feature = "mpeg2-worker")]
    decoder: Producer,
    /// The target of the show whose generation is current, captured beside
    /// it before a copy so the commit compares across the await.
    target: Option<usize>,
    generation: u64,
    /// The accepted source epoch. It identifies this open's decoder and
    /// stack together, and a show generation is meaningful only within it,
    /// D2.
    epoch: Epoch,
    /// The sample index whose converted frame is committed, or `None`
    /// before the first one. A second show of the same index returns the
    /// held frame without decoding.
    shown: Option<usize>,
    /// Reused conversion buffers, so a cine run reuses its own allocation.
    buffers: Buffers,
}

thread_local! {
    static VIDEO: RefCell<Option<VideoSession>> = const { RefCell::new(None) };
    // The waits live beside the session and not in it, so a release
    // settles the outstanding shows before it drops the session and their
    // tasks still read their own outcome.
    static WAITS: RefCell<Waits<Function>> = RefCell::new(Waits::default());
    static REFUSAL: RefCell<Option<(u32, String)>> = const { RefCell::new(None) };
    /// The current open intent, D2. A newer open retires an older pending
    /// candidate, which is disposed instead of installing once its
    /// asynchronous configuration completes after a newer intent.
    static OPEN_INTENT: Cell<u64> = const { Cell::new(0) };
}

fn with_video<T>(body: impl FnOnce(&mut VideoSession) -> T) -> Option<T> {
    VIDEO.with(|slot| {
        let Ok(mut slot) = slot.try_borrow_mut() else {
            return None;
        };
        slot.as_mut().map(body)
    })
}

fn record_refusal(code: u32, sentence: String) {
    REFUSAL.with(|slot| *slot.borrow_mut() = Some((code, sentence)));
}

fn clear_refusal() {
    REFUSAL.with(|slot| *slot.borrow_mut() = None);
}

fn last_refusal() -> Option<(u32, String)> {
    REFUSAL.with(|slot| slot.borrow().clone())
}

fn wake_all(resolvers: &[Function]) {
    for resolver in resolvers {
        let _ = resolver.call0(&JsValue::UNDEFINED);
    }
}

/// Record a refusal and settle every outstanding show with it, so a
/// decoder failure reaches each waiting promise by name.
fn refuse(refusal: VideoRefusal) {
    let sentence = refusal.to_string();
    let code = refusal.code();
    let woken = WAITS.with(|waits| waits.borrow_mut().refuse_all(refusal));
    wake_all(&woken);
    record_refusal(code, sentence);
}

/// Settle one show's own wait with its own refusal, the copy buffer being
/// busy or the like, and leave every other show alone.
fn refuse_one(epoch: u32, generation: u64, refusal: VideoRefusal) {
    let woken = WAITS.with(|waits| waits.borrow_mut().settle(epoch, generation, Err(refusal)));
    wake_all(&woken);
}

/// The sentence of a value the browser threw or passed to the error
/// callback: the string itself, or a `DOMException`'s name and message, S2.
fn js_string(value: &JsValue) -> String {
    if let Some(text) = value.as_string() {
        return text;
    }
    // Reflect.get throws for a value that is not an object, which reads as
    // an absent field.
    let field = |name: &str| {
        Reflect::get(value, &JsValue::from_str(name))
            .ok()
            .and_then(|field| field.as_string())
    };
    decoder_sentence(field("name").as_deref(), field("message").as_deref())
}

fn js_error_refusal(error: JsValue) -> VideoRefusal {
    VideoRefusal::Decoder(js_string(&error))
}

/// One promise and the resolver that settles it, for a wait a commit, a
/// later show, a release or a decoder error wakes later.
fn deferred() -> Result<(Promise, Function), VideoRefusal> {
    let cell: Rc<RefCell<Option<Function>>> = Rc::new(RefCell::new(None));
    let promise = Promise::new(&mut {
        let cell = Rc::clone(&cell);
        move |resolve, _| {
            if let Ok(mut slot) = cell.try_borrow_mut() {
                *slot = Some(resolve);
            }
        }
    });
    let Some(resolver) = cell.borrow().clone() else {
        return Err(VideoRefusal::Decoder(
            "the wait could not be armed".to_owned(),
        ));
    };
    Ok((promise, resolver))
}

/// The browser decoder the pure queue drives, one step at a time.
struct BrowserDecoder<'a> {
    decoder: &'a mut VideoDecoder,
}

impl DecodeTarget for BrowserDecoder<'_> {
    fn configure(&mut self, config: &DecoderConfig<'_>) -> Result<(), VideoRefusal> {
        let built = build_decoder_config(config)?;
        self.decoder.configure(&built).map_err(js_error_refusal)
    }

    fn reset(&mut self) -> Result<(), VideoRefusal> {
        self.decoder.reset().map_err(js_error_refusal)
    }

    fn decode(&mut self, chunk: &Chunk<'_>) -> Result<(), VideoRefusal> {
        let init = EncodedVideoChunkInit::new_with_u8_array(
            &Uint8Array::from(chunk.bytes),
            0,
            chunk_type(chunk.kind),
        );
        // The index is below the table's 2^21 samples, so the stamp is an
        // integer below 2^53 and the multiply is exact.
        init.set_timestamp_f64(f64::from(chunk.index) * 1_000_000.0);
        let encoded = web_sys::EncodedVideoChunk::new(&init).map_err(js_error_refusal)?;
        self.decoder.decode(&encoded).map_err(js_error_refusal)
    }
}

fn chunk_type(named: ChunkType) -> EncodedVideoChunkType {
    match named {
        ChunkType::Key => EncodedVideoChunkType::Key,
        ChunkType::Delta => EncodedVideoChunkType::Delta,
    }
}

fn plane_format_of(named: Option<VideoPixelFormat>) -> Result<PlaneFormat, VideoRefusal> {
    let named = match named {
        Some(VideoPixelFormat::I420) => "I420",
        Some(VideoPixelFormat::Nv12) => "NV12",
        Some(VideoPixelFormat::I420p10) => "I420P10",
        _ => return Err(VideoRefusal::Format),
    };
    plane_format(named).ok_or(VideoRefusal::Format)
}

/// An obsolete decoder's error. It belongs to its own source epoch, D2: it
/// must not refuse the replacement's waits or overwrite its refusal, so a
/// stale epoch's error is dropped here.
fn on_decoder_error(value: JsValue, epoch: &Epoch) {
    let source_epoch = epoch.get();
    let live = with_video(|video| video.epoch.get());
    if live != Some(source_epoch) {
        return;
    }
    refuse(VideoRefusal::Decoder(js_string(&value)));
}

/// The selected input of one owned open, the native form of AC24's
/// discriminated union. Re-exported from the pure module, which owns the
/// preparation both entries share.
use super::{OwnedInput, VideoOutcome};

/// Claim the owned bulk vector and stamp the shared open intent before any
/// validation of the input, AC24 step 1. The body is the pure module's
/// [`claim_owned_bytes`], run against this worker's actual session and its
/// one OPEN_INTENT cell, so the native tests of the transaction order are
/// tests of this exact body. A foreign or missing ticket refuses without
/// touching the allocation or the intent, so it can neither steal another
/// request's slot nor supersede a candidate. An owned ticket takes the
/// vector exactly once, and a length mismatch has already consumed that
/// vector and stamped the intent when it refuses, which retires an older
/// pending candidate and keeps the last accepted source.
fn claim_owned(ticket: u32, len: u32) -> Result<(u64, Vec<u8>), VideoRefusal> {
    let mut claimed = None;
    with_session(|session| {
        OPEN_INTENT.with(|cell| {
            claimed = super::claim_owned_bytes(session, cell, ticket, len).ok();
        });
    });
    match claimed {
        Some(bytes) => {
            let intent = OPEN_INTENT.with(Cell::get);
            Ok((intent, bytes))
        }
        None => Err(VideoRefusal::Ticket),
    }
}

/// The worker's synchronous video query, the actual caller of the shared
/// adapter body [`super::video_query_readback`]. The session is reached
/// through the existing `with_session` try-borrow, so a busy session
/// refuses 14 without panicking a `RefCell` borrow and without touching
/// any slot. The actual VIDEO slot is resolved into the tri-state
/// [`super::VideoQuerySource`] BEFORE any ticket is consumed: its own
/// borrow conflict is busy 14, an absent or released source is the per-row
/// released 17, and an open source lends its accepted epoch. A foreign
/// ticket's owner keeps its bytes, because the shared body only ever
/// consumes through `Session::take_bulk`. The actual OPEN_INTENT cell is
/// passed to the body, which never reads or writes it, so a query cannot
/// supersede a candidate awaiting support and never calls
/// [`claim_owned`], the only path here that stamps it.
///
/// The refusal is the binary envelope alone: a pre-parse busy or ticket
/// refusal is the 12-byte global prefix, and nothing here records a
/// global video refusal, settles a wait or drives a decoder callback,
/// because the shared body and this wrapper touch no refusal slot, no
/// `WAITS` record and no decoder.
fn video_query(ticket: u32, len: u32) -> Vec<u8> {
    let mut outcome = None;
    let ran = with_session(|session| {
        // Resolve the actual VIDEO slot first, and keep its own borrow
        // conflict a Busy that the shared body answers BEFORE any ticket
        // is consumed, so a query during another borrow neither steals a
        // slot nor reports a released source.
        let source = VIDEO.with(|slot| match slot.try_borrow() {
            Err(_busy) => super::VideoQuerySource::Busy,
            Ok(video) => match video.as_ref() {
                None => super::VideoQuerySource::Absent,
                Some(video) => super::VideoQuerySource::Epoch(video.epoch.get()),
            },
        });
        OPEN_INTENT.with(|intent| {
            outcome = Some(super::video_query_readback(
                session, source, intent, ticket, len,
            ));
        });
    });
    match (ran, outcome) {
        (Some(()), Some(bytes)) => bytes,
        // The session try-borrow itself was refused, the same global 14
        // with no slot touched, before anything else about this call.
        _ => super::query::query_engine::global_refusal(VideoRefusal::Busy.code()),
    }
}

/// The shared candidate pipeline both entries run under one stamped intent,
/// from the prepared source to the install, AC24 steps 3 and 4. Every
/// continuation after an await re-qualifies the intent, a stale candidate
/// settles Superseded and disposes only its own decoder, and only a
/// successful current acceptance closes the previous decoder, installs the
/// stack and retires the previous source's pending shows. There is no
/// select before acceptance, so a refused candidate never clears the
/// accepted session's committed samples.
///
/// Ok carries the accepted source's actual stack epoch beside its own
/// metadata, both captured in the same synchronous stretch as the install,
/// so the caller's outcome cannot drift from what was installed.
async fn install_candidate(
    intent: u64,
    source: VideoSource,
    destination: Destination,
) -> Result<(u32, Vec<u8>), VideoRefusal> {
    // An MPEG-2 source has no WebCodecs entry, 1b step 3: it skips the
    // decoder configuration, the support answer and the decoder object and
    // still configures the stack of one key per sample.
    #[cfg(feature = "mpeg2-worker")]
    if source.is_rust_producer() {
        return install_rust_candidate(source, destination);
    }
    let config = decoder_config(&source)?;
    // The support answer is held and compared against this candidate's own
    // intent before either outcome propagates: a stale continuation settles
    // Superseded whether its answer was false, an error or a support, so
    // its own refusal can never overwrite a newer operation's recorded
    // refusal, and a stale support can never install.
    let supported = config_supported(&config).await;
    if OPEN_INTENT.with(|slot| slot.get()) != intent {
        // A newer open was issued while this one configured. The candidate
        // is disposed without closing or replacing the last accepted
        // source, D2, whatever its own answer was.
        return Err(VideoRefusal::Superseded);
    }
    if !supported? {
        return Err(VideoRefusal::Unsupported);
    }
    // The callbacks reach the source through the thread local, which holds
    // the new session before any decode can queue a chunk. Each open's
    // callbacks carry that open's own epoch slot, D2.
    let epoch: Epoch = Rc::new(Cell::new(0));
    let output_epoch = Rc::clone(&epoch);
    let output: Closure<dyn FnMut(VideoFrame)> =
        Closure::wrap(Box::new(move |frame: VideoFrame| {
            on_output(frame, &output_epoch);
        }));
    let error_epoch = Rc::clone(&epoch);
    let error: Closure<dyn FnMut(JsValue)> = Closure::wrap(Box::new(move |value: JsValue| {
        on_decoder_error(value, &error_epoch);
    }));
    let decoder = VideoDecoder::new(&VideoDecoderInit::new(
        error.as_ref().unchecked_ref::<Function>(),
        output.as_ref().unchecked_ref::<Function>(),
    ))
    .map_err(js_error_refusal)?;
    if let Err(refused) = decoder.configure(&config) {
        let _closed = decoder.close();
        return Err(js_error_refusal(refused));
    }
    // The stack is the last fallible step, and a refused stack leaves the
    // session's installed stack as it was, so the previous video still
    // commits under its own epoch.
    let samples = source.table().samples().len();
    // The accepted source's own metadata, read from the candidate before it
    // is installed, so the outcome carries this open's source and never a
    // later read of whichever source is then current.
    let metadata = source.metadata_json();
    let stack_epoch = match with_session(|session| configure_stack_of(session, samples)) {
        Some(Ok(epoch)) => epoch,
        Some(Err(refusal)) => {
            let _closed = decoder.close();
            return Err(refusal);
        }
        None => {
            let _closed = decoder.close();
            return Err(VideoRefusal::CodedSize);
        }
    };
    // The epoch is live before the install: no chunk is queued yet, so no
    // output of this decoder can fire before its own open holds it, D2.
    epoch.set(stack_epoch);
    // Past this point the open cannot fail. The previous decoder closes, so
    // its callbacks cannot fire into the session this open replaces, and
    // every show still outstanding settles by name.
    with_video(|video| {
        let _closed = video.decoder.close();
    });
    let superseded = WAITS.with(|waits| waits.borrow_mut().refuse_all(VideoRefusal::Superseded));
    VIDEO.with(|slot| {
        *slot.borrow_mut() = Some(VideoSession {
            source,
            destination,
            folder_show: None,
            #[cfg(not(feature = "mpeg2-worker"))]
            decoder,
            #[cfg(not(feature = "mpeg2-worker"))]
            _output: output,
            #[cfg(not(feature = "mpeg2-worker"))]
            _error: error,
            #[cfg(feature = "mpeg2-worker")]
            decoder: Producer::WebCodecs {
                decoder,
                _output: output,
                _error: error,
            },
            target: None,
            generation: 0,
            epoch,
            shown: None,
            buffers: Buffers::default(),
        });
    });
    wake_all(&superseded);
    Ok((stack_epoch, metadata))
}

/// Install a Rust producer's candidate, 1b step 3. There is no decoder
/// object, no support answer and no callback to build, so the open is one
/// synchronous stretch: no await sits between its steps, so no newer
/// intent can supersede it, and the WebCodecs open's own intent check,
/// which guards the await of the support answer, has nothing to guard
/// here. The stack is the one fallible step, and a refused stack leaves
/// the session's installed stack as it was, so the previous video still
/// commits under its own epoch.
#[cfg(feature = "mpeg2-worker")]
fn install_rust_candidate(
    source: VideoSource,
    destination: Destination,
) -> Result<(u32, Vec<u8>), VideoRefusal> {
    let samples = source.table().samples().len();
    // The accepted source's own metadata, read from the candidate before it
    // is installed, so the outcome carries this open's source and never a
    // later read of whichever source is then current.
    let metadata = source.metadata_json();
    let stack_epoch = match with_session(|session| configure_stack_of(session, samples)) {
        Some(Ok(epoch)) => epoch,
        Some(Err(refusal)) => return Err(refusal),
        None => return Err(VideoRefusal::CodedSize),
    };
    // The epoch is live at the install: no decode can fire before its own
    // open holds it, D2.
    let epoch: Epoch = Rc::new(Cell::new(stack_epoch));
    // The previous open's decoder closes, so its callbacks cannot fire
    // into the session this open replaces, and every show still
    // outstanding settles by name.
    with_video(|video| {
        let _ = video.decoder.close();
    });
    let superseded = WAITS.with(|waits| waits.borrow_mut().refuse_all(VideoRefusal::Superseded));
    VIDEO.with(|slot| {
        *slot.borrow_mut() = Some(VideoSession {
            source,
            destination,
            folder_show: None,
            decoder: Producer::Rust,
            target: None,
            generation: 0,
            epoch,
            shown: None,
            buffers: Buffers::default(),
        });
    });
    wake_all(&superseded);
    Ok((stack_epoch, metadata))
}

/// Prepare the claimed bytes through the one shared preparation and run the
/// candidate pipeline under their stamped intent, AC24 steps 2 and 3. A
/// newer invalid body refuses here exactly as a newer invalid raw stream
/// does, having already superseded an older pending candidate, and a
/// successful preparation is not the start of a fresh intent.
async fn open_claimed(
    intent: u64,
    bytes: Vec<u8>,
    input: &OwnedInput,
    destination: Destination,
) -> Result<(u32, Vec<u8>), VideoRefusal> {
    let source = super::prepare_owned(bytes, input)?;
    install_candidate(intent, source, destination).await
}

/// The folder destination never opens an MPEG-2 source, Q4's ruling: the
/// native process decodes the stream, so a misrouted open is named rather
/// than decoded twice, 1b step 7. The plain build's own open refuses the
/// codec already, so this names the misroute in the mpeg2 build, whose
/// open would otherwise decode it.
#[cfg(feature = "mpeg2-worker")]
fn refuse_folder_mpeg2(input: &OwnedInput) -> Result<(), VideoRefusal> {
    if let OwnedInput::Raw { uid, .. } = input
        && codec_for_transfer_syntax(uid) == Some(VideoCodec::Mpeg2)
    {
        return Err(VideoRefusal::Mpeg2(
            "a folder source decoded by the local process",
        ));
    }
    Ok(())
}

/// The decoder's configuration, from the demuxer's own.
fn decoder_config(source: &VideoSource) -> Result<VideoDecoderConfig, VideoRefusal> {
    // A Rust producer's open skips this entirely, 1b step 3, so the
    // invariant names the path that can no longer reach it.
    #[cfg(not(feature = "mpeg2-worker"))]
    let config = source.decoder_config().ok_or(VideoRefusal::Mpeg2)?;
    #[cfg(feature = "mpeg2-worker")]
    let config = source.decoder_config().ok_or(VideoRefusal::Mpeg2(
        "a WebCodecs queue for a Rust-decoded stream",
    ))?;
    build_decoder_config(&config)
}

/// The browser configuration one pure configuration names. The queue's
/// reconfigure after a reset and the open build theirs through this one
/// builder, so the description record is read in one place. Latency is
/// optimized, Q2: the decoder outputs as soon as its window allows instead
/// of holding pictures for the stream's full reorder depth.
fn build_decoder_config(config: &DecoderConfig<'_>) -> Result<VideoDecoderConfig, VideoRefusal> {
    let built = VideoDecoderConfig::new(config.codec_string);
    if let Some(description) = config.description {
        built.set_description_u8_array(&Uint8Array::from(description));
    }
    built.set_optimize_for_latency(true);
    Ok(built)
}

/// Whether the browser reports a decoder for `config`.
async fn config_supported(config: &VideoDecoderConfig) -> Result<bool, VideoRefusal> {
    let promise = VideoDecoder::is_config_supported(config);
    let value = JsFuture::from(promise.unchecked_into::<Promise>())
        .await
        .map_err(js_error_refusal)?;
    let support = VideoDecoderSupport::from(value);
    Ok(support.get_supported() == Some(true))
}

/// One frame's copy, held by the worker between the `copyTo` await and the
/// synchronous landing that follows it.
struct CopiedFrame {
    format: PlaneFormat,
    columns: usize,
    rows: usize,
    /// The transient buffer `copyTo` wrote, owned by this worker and never
    /// a view of wasm memory, R7.
    buffer: ArrayBuffer,
    payload_offset: u32,
    payload_length: u32,
    folder_layout: Option<FolderCopyLayout>,
}

/// Copy one frame's visible rectangle into a transient buffer and close the
/// frame, R7 and R8. The close is the finally of the copy: the frame is
/// observed closed in the continuation where its `copyTo` settles, before
/// that continuation lands the copy, and also when the copy rejects or
/// throws.
async fn copy_frame(
    frame: &VideoFrame,
    folder: Option<&FolderCopy>,
) -> Result<CopiedFrame, VideoRefusal> {
    let copied = copy_frame_inner(frame, folder).await;
    frame.close();
    copied
}

/// The copy's own invocation through the static caught boundary, D1. The
/// generated `copyTo` import is infallible, so a synchronous throw inside
/// it would escape the wasm call and leave the frame open with its show
/// unsettled, D10. `Reflect::get` and `Function::call2` are the existing
/// caught call machinery: the method is read off the frame, and its call
/// returns a synchronous throw as an `Err` instead of escaping. Nothing
/// is constructed from a string, so the route runs under the documented
/// worker policy whose `script-src 'self' 'wasm-unsafe-eval'` refuses
/// dynamic evaluation, and no wider permission is admitted.
///
/// # Errors
///
/// [`VideoRefusal::Decoder`] when the frame has no `copyTo` method, the
/// method is not callable, or the invocation itself throws or rejects.
fn copy_promise(frame: &VideoFrame, buffer: &JsValue) -> Result<Promise, VideoRefusal> {
    let method = Reflect::get(frame.as_ref(), &JsValue::from_str("copyTo"))
        .map_err(|_| VideoRefusal::Decoder("the video frame has no copyTo method".to_owned()))?;
    let method = method.dyn_into::<Function>().map_err(|_| {
        VideoRefusal::Decoder("the video frame's copyTo is not callable".to_owned())
    })?;
    let returned = method
        .call1(frame.as_ref(), buffer)
        .map_err(js_error_refusal)?;
    Ok(returned.unchecked_into::<Promise>())
}

async fn copy_frame_inner(
    frame: &VideoFrame,
    folder: Option<&FolderCopy>,
) -> Result<CopiedFrame, VideoRefusal> {
    let format = plane_format_of(frame.format())?;
    let (columns, rows) = copy_extent(FrameGeometry {
        visible: frame
            .visible_rect()
            .map(|rect| (rect.width(), rect.height())),
        display: (frame.display_width(), frame.display_height()),
    })?;
    let size = frame.allocation_size().map_err(js_error_refusal)?;
    let folder_layout = folder
        .map(|folder| {
            FolderCopyLayout::new(
                format,
                columns,
                rows,
                size,
                folder.bits_stored,
                folder.visible,
            )
        })
        .transpose()?;
    let payload_offset = if folder_layout.is_some() { 48 } else { 0 };
    let buffer = ArrayBuffer::new(folder_layout.as_ref().map_or(size, |layout| layout.total));
    let payload_view;
    let destination = if folder_layout.is_some() {
        payload_view = Uint8Array::new_with_byte_offset_and_length(&buffer, payload_offset, size);
        payload_view.as_ref()
    } else {
        buffer.as_ref()
    };
    let promise = copy_promise(frame, destination)?;
    JsFuture::from(promise).await.map_err(js_error_refusal)?;
    Ok(CopiedFrame {
        format,
        columns,
        rows,
        buffer,
        payload_offset,
        payload_length: size,
        folder_layout,
    })
}

/// The output callback. The frame belongs to the open whose decoder bound
/// this callback, and its epoch scopes it, D2: an obsolete open's frame
/// closes under the existing lifetime rule and never publishes. The pure
/// decision notes the output and says whether the frame is the current
/// show's target. Any other frame closes here, and the target's copy runs
/// in its own task under the show's generation and source epoch.
fn on_output(frame: VideoFrame, epoch: &Epoch) {
    let source_epoch = epoch.get();
    let live = with_video(|video| (video.epoch.get(), video.target, video.generation));
    let Some((live_epoch, _live_target, _live_generation)) = live else {
        frame.close();
        return;
    };
    if live_epoch != source_epoch {
        frame.close();
        return;
    }
    let presentation = super::presentation_of_timestamp_f64(frame.timestamp());
    let decision = with_video(|video| {
        super::on_output(
            &mut video.source,
            presentation,
            video.target,
            video.generation,
        )
    });
    let Some(OutputAction::Copy { generation }) = decision else {
        frame.close();
        return;
    };
    WAITS.with(|waits| waits.borrow_mut().receive(source_epoch, generation));
    // The source epoch is captured before the copy's await: the epoch the
    // frame belongs to is the epoch its landing is checked against, D2.
    let copy_epoch = source_epoch;
    let folder = with_video(|video| match (&video.destination, video.folder_show) {
        (Destination::Library, _) => Ok(None),
        (Destination::Folder(upload), Some(show)) => {
            let size = video.source.table.codec_config().visible_size;
            Ok(Some(FolderCopy {
                upload: upload.clone(),
                show,
                bits_stored: video.source.bits_stored,
                visible: (
                    usize::try_from(size.width).map_err(|_| VideoRefusal::CodedSize)?,
                    usize::try_from(size.height).map_err(|_| VideoRefusal::CodedSize)?,
                ),
            }))
        }
        _ => Err(VideoRefusal::Format),
    });
    let folder = match folder {
        Some(Ok(folder)) => folder,
        _ => {
            frame.close();
            refuse_one(copy_epoch, generation, VideoRefusal::Format);
            return;
        }
    };
    spawn_local(async move {
        let landed = match copy_frame(&frame, folder.as_ref()).await {
            Ok(copied) => match folder {
                Some(folder) => {
                    upload_copy(copied, folder, presentation, generation, copy_epoch).await
                }
                None => land_copy(&copied, presentation, generation, copy_epoch),
            },
            Err(refusal) => Err(refusal),
        };
        match landed {
            // The show was settled while its copy ran, superseded, released
            // or refused, so the copy is dropped and nothing commits.
            Ok(false) => {}
            Ok(true) => {
                with_video(|video| video.shown = Some(presentation));
                let woken =
                    WAITS.with(|waits| waits.borrow_mut().settle(copy_epoch, generation, Ok(())));
                wake_all(&woken);
            }
            // A copy or landing failure belongs to the frame's own show.
            Err(refusal) => refuse_one(copy_epoch, generation, refusal),
        }
    });
}

/// Every asynchronous copy/upload continuation qualifies the same show owner.
fn copy_is_current(target: usize, generation: u64, epoch: u32) -> bool {
    with_video(|video| (video.epoch.get(), video.target, video.generation))
        == Some((epoch, Some(target), generation))
        && WAITS.with(|waits| waits.borrow().may_commit(epoch, generation))
}

async fn upload_copy(
    copied: CopiedFrame,
    folder: FolderCopy,
    target: usize,
    generation: u64,
    epoch: u32,
) -> Result<bool, VideoRefusal> {
    if !copy_is_current(target, generation, epoch) {
        return Ok(false);
    }
    let layout = copied.folder_layout.as_ref().ok_or(VideoRefusal::Format)?;
    let sample = u32::try_from(target).map_err(|_| VideoRefusal::OutOfRange)?;
    let header = layout.header(folder.show, sample, epoch);
    Uint8Array::new_with_byte_offset_and_length(&copied.buffer, 0, 48).copy_from(&header);
    let refusal = || VideoRefusal::Decoder("the folder video upload was refused".to_owned());
    let returned = folder
        .upload
        .call1(&JsValue::UNDEFINED, copied.buffer.as_ref())
        .map_err(|_| refusal())?;
    let result = JsFuture::from(Promise::resolve(&returned)).await;
    // An obsolete response cannot settle, refuse or publish a newer show.
    if !copy_is_current(target, generation, epoch) {
        return Ok(false);
    }
    if result.map_err(|_| refusal())?.as_bool() != Some(true) {
        return Err(refusal());
    }
    Ok(true)
}

/// Land one settled copy, synchronously from the check to the commit, so
/// nothing can settle the show between them. `Ok(false)` when the show may
/// no longer commit, D3: the commit checks the show's own outcome as well
/// as the live generation, and the captured source epoch against the live
/// one, D2.
fn land_copy(
    copied: &CopiedFrame,
    target: usize,
    generation: u64,
    source_epoch: u32,
) -> Result<bool, VideoRefusal> {
    if !copy_is_current(target, generation, source_epoch) {
        return Ok(false);
    }
    let landing = Landing {
        format: copied.format,
        columns: copied.columns,
        rows: copied.rows,
        size: copied.payload_length,
        target,
        epoch: source_epoch,
    };
    // Channel 2's copy from the transient buffer into the core's slot, made
    // and let go inside this call.
    let fill = |slot: &mut [u8]| {
        let bytes = Uint8Array::new_with_byte_offset_and_length(
            &copied.buffer,
            copied.payload_offset,
            copied.payload_length,
        );
        if usize::try_from(bytes.length()).ok() != Some(slot.len()) {
            return Err(VideoRefusal::Format);
        }
        bytes.copy_to(slot);
        Ok(())
    };
    let landed = with_video(|video| {
        with_session(|session| {
            land_frame(session, &video.source, &mut video.buffers, landing, fill)
        })
    });
    match landed {
        Some(Some(result)) => result.map(|()| true),
        _ => Err(VideoRefusal::Decoder(
            "the video source is not open".to_owned(),
        )),
    }
}

/// One show. The frame is committed under its sample index when the decoder
/// produces it, and the shell's own draw machinery presents it as any
/// colour frame.
async fn show(index: usize, folder: Option<FolderShow>) -> Result<(), VideoRefusal> {
    // A Library request never bypasses the Folder native reservation contract.
    let matches_destination = with_video(|video| {
        matches!(
            (&video.destination, folder),
            (Destination::Library, None) | (Destination::Folder(_), Some(_))
        )
    });
    match matches_destination {
        Some(true) => {}
        Some(false) => return Err(VideoRefusal::Format),
        None => {
            return Err(VideoRefusal::Decoder(
                "the video source is not open".to_owned(),
            ));
        }
    }
    // The plan comes first, so a refusal never disturbs an outstanding
    // show.
    #[cfg(not(feature = "mpeg2-worker"))]
    let plan = match with_video(|video| video.source.plan(index)) {
        Some(Ok(plan)) => plan,
        Some(Err(refusal)) => return Err(refusal),
        None => {
            return Err(VideoRefusal::Decoder(
                "the video source is not open".to_owned(),
            ));
        }
    };
    // A Rust producer has no WebCodecs plan, 1b step 4: its synchronous
    // branch below decodes and commits without one, and the plan here is
    // the WebCodecs reorder model alone.
    #[cfg(feature = "mpeg2-worker")]
    let plan = match with_video(|video| match &video.decoder {
        Producer::Rust => Ok(None),
        Producer::WebCodecs { .. } => video.source.plan(index).map(Some),
    }) {
        Some(Ok(plan)) => plan,
        Some(Err(refusal)) => return Err(refusal),
        None => {
            return Err(VideoRefusal::Decoder(
                "the video source is not open".to_owned(),
            ));
        }
    };
    // A second show of the shown sample returns the held frame without
    // decoding, the ownership table's rule, but only while no conflicting
    // choice is pending, D1. A return to the visible target is the latest
    // intent: the outstanding show retires by name and its late copy may
    // neither commit nor emit, and the held frame still answers.
    let outstanding = WAITS.with(|waits| waits.borrow().has_outstanding());
    // Decoder history survives Scroll, but Session commitment does not.
    // Both held returns require the real source, selected index and samples.
    let shown_now = with_video(|video| (video.shown, video.epoch.get()))
        .and_then(|(shown, epoch)| {
            with_session(|session| super::held_frame_committed(session, shown, index, epoch))
        })
        .unwrap_or(false);
    if folder.is_none() && super::held_frame_answers(shown_now, outstanding) {
        return Ok(());
    }
    if folder.is_none() && shown_now {
        let retired = WAITS.with(|waits| waits.borrow_mut().refuse_all(VideoRefusal::Superseded));
        wake_all(&retired);
        return Ok(());
    }
    // The generation assigned here is the one the copy task compares
    // against, across its await, within the accepted source's epoch, D2.
    let generation = match with_video(|video| {
        video.generation = video.generation.wrapping_add(1);
        video.target = Some(index);
        video.folder_show = folder;
        video.generation
    }) {
        Some(generation) => generation,
        None => {
            return Err(VideoRefusal::Decoder(
                "the video source is not open".to_owned(),
            ));
        }
    };
    let epoch = with_video(|video| video.epoch.get()).unwrap_or(0);
    // A second concurrent show settles the first with a named refusal
    // rather than dropping its promise, D4.
    let superseded = WAITS.with(|waits| waits.borrow_mut().begin(epoch, generation));
    wake_all(&superseded);
    #[cfg(not(feature = "mpeg2-worker"))]
    let result = show_until(plan, epoch, generation).await;
    #[cfg(not(feature = "mpeg2-worker"))]
    WAITS.with(|waits| waits.borrow_mut().remove(epoch, generation));
    // 1b step 4: a Rust producer's branch is synchronous, with no await,
    // so nothing can interleave with the decode inside the worker's event
    // loop. The WebCodecs branch awaits its show.
    #[cfg(feature = "mpeg2-worker")]
    let result = match plan {
        None => {
            let result = show_rust(index, epoch, generation);
            WAITS.with(|waits| waits.borrow_mut().remove(epoch, generation));
            result
        }
        Some(plan) => {
            let result = show_until(plan, epoch, generation).await;
            WAITS.with(|waits| waits.borrow_mut().remove(epoch, generation));
            result
        }
    };
    result
}

/// The Rust producer's synchronous show, 1b step 4. It decodes the sample
/// with the source's MPEG-2 session and lands the planes under the sample
/// index, with no await between them, so nothing can interleave with the
/// decode inside the worker's event loop. The caller has already bumped
/// the generation and begun the wait, so the same epoch and generation
/// guards hold, D2, and a refused decode commits nothing and leaves the
/// shown frame as it was.
#[cfg(feature = "mpeg2-worker")]
fn show_rust(index: usize, epoch: u32, _generation: u64) -> Result<(), VideoRefusal> {
    let landing = with_video(|video| {
        let config = video.source.table().codec_config();
        let columns = config.visible_size.width;
        let rows = config.visible_size.height;
        let columns = usize::try_from(columns).map_err(|_| VideoRefusal::CodedSize)?;
        let rows = usize::try_from(rows).map_err(|_| VideoRefusal::CodedSize)?;
        let size = video_plane_layout(PlaneFormat::I420, columns, rows)
            .map_err(|_| VideoRefusal::CodedSize)?
            .required_bytes();
        Ok(Landing {
            format: PlaneFormat::I420,
            columns,
            rows,
            size: u32::try_from(size).map_err(|_| VideoRefusal::CodedSize)?,
            target: index,
            epoch,
        })
    })
    .unwrap_or_else(|| {
        Err(VideoRefusal::Decoder(
            "the video source is not open".to_owned(),
        ))
    });
    let landing = landing?;
    let landed = with_video(|video| {
        with_session(|session| {
            video.source.decode_rust(index, &mut video.buffers.planes)?;
            land_planes(session, &video.source, &mut video.buffers, landing)
        })
    });
    match landed {
        Some(Some(result)) => {
            result?;
            with_video(|video| video.shown = Some(index));
            Ok(())
        }
        _ => Err(VideoRefusal::Decoder(
            "the video source is not open".to_owned(),
        )),
    }
}

/// One `setTimeout` tick as a promise that resolves with `true`, so the
/// race in [`backstop`] can tell the tick from the show's own resolver,
/// which resolves with `undefined`. The video worker has no `window`, so
/// the timer is read off the global this module runs in, the way the render
/// surface reaches the clock. A missing `setTimeout` leaves the tick
/// unresolved, so the backstop never fires and the show survives on its
/// own path.
fn tick_promise(millis: u64) -> Promise {
    let mut resolve = None;
    let promise = Promise::new(&mut |res, _| resolve = Some(res));
    if let Some(res) = resolve {
        let wake = Closure::once_into_js(move || {
            let _ = res.call1(&JsValue::UNDEFINED, &JsValue::from_bool(true));
        });
        let global = js_sys::global();
        if let Ok(set) = js_sys::Reflect::get(&global, &JsValue::from_str("setTimeout"))
            && let Ok(set) = set.dyn_into::<Function>()
        {
            let delay = u32::try_from(millis).unwrap_or(u32::MAX);
            let _ = set.call2(
                &JsValue::UNDEFINED,
                &wake,
                &JsValue::from_f64(f64::from(delay)),
            );
        }
    }
    promise
}

/// The backstop of one show whose span is queued, Q2 and R14: a show must
/// resolve whatever the decoder's output window is. The wait bound when the
/// stream carries no timescale to read a frame duration from is twice
/// [`super::BACKSTOP_FLOOR_MS`], which the source's own
/// [`super::VideoSource::backstop_bounds`] computes, so no bound is under
/// twice the floor. Each tick consults the stateful
/// [`super::BackstopClock`], which owns the elapsed times: the target has
/// the stream's bound, counted from the first tick the decoder's dequeue
/// count reaches 0, to be output, and the ceiling since the span was queued
/// flushes whether or not the queue drained, R13. A window larger than
/// the modelled depth never outputs it, so the bounded wait ends in the
/// flush, whose feed state drops when it is issued, R12, whose depth
/// rises when the queue had drained and the flush emitted the target,
/// R11 and R17, and which settles the show by the flush's own rule.
/// `Ok(())` when the show resolved or its copy is in flight, and the
/// caller awaits the resolver.
async fn backstop(epoch: u32, generation: u64, settled: &Promise) -> Result<(), VideoRefusal> {
    // The bounds fall back to the source's own minimum, twice the floor,
    // when no source is open to read them from, D4.
    let (bound, ceiling) = with_video(|video| {
        let target = video.target.unwrap_or(0);
        video.source.backstop_bounds(target)
    })
    .unwrap_or((
        BACKSTOP_FLOOR_MS * 2,
        BACKSTOP_FLOOR_MS * 2 * BACKSTOP_CEILING_MULTIPLE,
    ));
    let mut clock = BackstopClock::new(bound, ceiling);
    loop {
        let tick = tick_promise(clock.tick_ms());
        let raced_list = Array::of2(&settled.clone(), &tick);
        let raced = JsFuture::from(Promise::race(raced_list.as_ref()))
            .await
            .map_err(js_error_refusal)?;
        // The show's own resolver resolves with `undefined`, so `true` is
        // this module's tick and nothing else.
        if raced.as_bool() != Some(true) {
            return Ok(());
        }
        let received = WAITS.with(|waits| waits.borrow().received(epoch, generation));
        let drained = with_video(|video| video.decoder.decode_queue_size()) == Some(0);
        match clock.tick(received, drained) {
            BackstopDecision::Return => return Ok(()),
            BackstopDecision::Wait => continue,
            BackstopDecision::Flush => {}
        }
        #[cfg(not(feature = "mpeg2-worker"))]
        let Some(flush) = with_video(|video| video.decoder.flush()) else {
            return Err(VideoRefusal::Decoder(
                "the video source is not open".to_owned(),
            ));
        };
        #[cfg(feature = "mpeg2-worker")]
        let Some(flush) =
            with_video(|video| video.decoder.webcodecs().map(|decoder| decoder.flush())).flatten()
        else {
            return Err(VideoRefusal::Decoder(
                "the video source is not open".to_owned(),
            ));
        };
        // The feed state drops when the flush is issued, before its await,
        // so a show arriving during the flush plans a reset, R12.
        with_video(|video| video.source.flush_step(FlushMoment::Issued));
        let flushed = JsFuture::from(flush.unchecked_into::<Promise>()).await;
        let verdict = WAITS.with(|waits| waits.borrow_mut().after_flush(epoch, generation));
        // The depth rises only when the queue had drained and the flush
        // emitted the target, R11 and R17. The verdict is cloned for the
        // raise because the return below still reads it.
        with_video(|video| {
            video.source.flush_step(FlushMoment::Settled {
                drained,
                verdict: verdict.clone(),
            })
        });
        return match verdict {
            FlushVerdict::Settled(Err(VideoRefusal::NoOutput)) => Err(flushed
                .err()
                .map_or(VideoRefusal::NoOutput, js_error_refusal)),
            FlushVerdict::Settled(outcome) => outcome,
            FlushVerdict::AwaitCopy => Ok(()),
        };
    }
}

/// The wait of one show, whose resolver lives under its source epoch and
/// generation, D2.
async fn show_until(plan: Plan, epoch: u32, generation: u64) -> Result<(), VideoRefusal> {
    // The resolver is armed before the first chunk is queued, so an output
    // that fires during the queue cannot miss it.
    let (settled, resolver) = deferred()?;
    WAITS.with(|waits| waits.borrow_mut().arm(epoch, generation, resolver));
    let queued = with_video(|video| {
        #[cfg(not(feature = "mpeg2-worker"))]
        let mut decoder = BrowserDecoder {
            decoder: &mut video.decoder,
        };
        #[cfg(not(feature = "mpeg2-worker"))]
        let queued = queue(&video.source, &mut decoder, plan);
        // A Rust producer never plans, 1b step 4, so its shows never reach
        // this queue and the invariant names the path.
        #[cfg(feature = "mpeg2-worker")]
        let queued = match video.decoder.webcodecs() {
            Some(decoder) => {
                let mut decoder = BrowserDecoder { decoder };
                queue(&video.source, &mut decoder, plan)
            }
            None => Err(VideoRefusal::Mpeg2(
                "a WebCodecs queue for a Rust-decoded stream",
            )),
        };
        // Every chunk of the span was handed to the decoder. What it has
        // emitted is noted only by the output callback, D3. A failed queue
        // leaves the state alone: the decoder's error event refuses every
        // show.
        if queued.is_ok() {
            video.source.note_fed(plan);
        }
        queued
    });
    match queued {
        Some(Ok(())) => {}
        Some(Err(refusal)) => return Err(refusal),
        None => {
            return Err(VideoRefusal::Decoder(
                "the video source is not open".to_owned(),
            ));
        }
    }
    if !plan.flush {
        // The backstop, Q2: a show must resolve whatever the decoder's
        // output window is. It returns once the show resolved or its copy
        // is in flight, and errs when its own flush settled a refusal.
        backstop(epoch, generation, &settled).await?;
    }
    if plan.flush {
        // The target is among the table's last frames, which only a flush
        // emits. A flush makes the decoder demand a key chunk next, so the
        // feed state drops when the flush is issued, before its await,
        // R12, and the next show re-decodes from its own start point.
        #[cfg(not(feature = "mpeg2-worker"))]
        let Some(flush) = with_video(|video| video.decoder.flush()) else {
            return Err(VideoRefusal::Decoder(
                "the video source is not open".to_owned(),
            ));
        };
        #[cfg(feature = "mpeg2-worker")]
        let Some(flush) =
            with_video(|video| video.decoder.webcodecs().map(|decoder| decoder.flush())).flatten()
        else {
            return Err(VideoRefusal::Decoder(
                "the video source is not open".to_owned(),
            ));
        };
        with_video(|video| video.source.flush_step(FlushMoment::Issued));
        let flushed = JsFuture::from(flush.unchecked_into::<Promise>()).await;
        // Every output the flush produced has run its callback by now, but
        // the target's copy may still be in flight, so the show decides
        // only once that copy settles, D3.
        match WAITS.with(|waits| waits.borrow_mut().after_flush(epoch, generation)) {
            FlushVerdict::Settled(Err(VideoRefusal::NoOutput)) => {
                return Err(flushed
                    .err()
                    .map_or(VideoRefusal::NoOutput, js_error_refusal));
            }
            FlushVerdict::Settled(outcome) => return outcome,
            FlushVerdict::AwaitCopy => {}
        }
    }
    JsFuture::from(settled).await.map_err(js_error_refusal)?;
    WAITS
        .with(|waits| waits.borrow_mut().take(epoch, generation))
        .unwrap_or(Err(VideoRefusal::Superseded))
}

/// The metadata the shell reads, or empty when no source is open.
fn metadata() -> Vec<u8> {
    with_video(|video| video.source.metadata_json()).unwrap_or_default()
}

/// Drop the decoder and the source. The shown frame stays, and any show
/// still outstanding settles with its own named refusal rather than
/// dropping its promise, D4. The video holds no bulk slot here to release,
/// because [`land_frame`] takes the slot and frees it inside one
/// synchronous stretch, and a copy still awaiting `copyTo` holds only its
/// own transient buffer, which it drops once it finds its show refused, D1.
fn release() {
    // The release retires every pending open, so a candidate whose support
    // answer is still held cannot reinstall after the release returns: its
    // intent no longer matches the current one, and its continuation
    // settles Superseded, the existing lifecycle policy for a released
    // source's shows applied to its opens. A wrapping increment that maps
    // zero to one keeps the count off the no-intent sentinel.
    OPEN_INTENT.with(|slot| {
        let next = slot.get().wrapping_add(1);
        slot.set(if next == 0 { 1 } else { next });
    });
    let woken = WAITS.with(|waits| waits.borrow_mut().refuse_all(VideoRefusal::Released));
    with_video(|video| {
        let _ = video.decoder.close();
    });
    VIDEO.with(|slot| *slot.borrow_mut() = None);
    wake_all(&woken);
}

/// Record an open's refusal unless it is a superseded candidate's own
/// settlement. A superseded candidate can neither clear the native current
/// refusal nor the accepted source, so its Superseded sentence never
/// overwrites a newer operation's recorded refusal.
fn record_open_refusal(refusal: &VideoRefusal) {
    if *refusal != VideoRefusal::Superseded {
        let sentence = refusal.to_string();
        record_refusal(refusal.code(), sentence);
    }
}

/// The exports.
pub mod exports {
    use wasm_bindgen::prelude::wasm_bindgen;

    /// Open a video source over the outstanding bulk bytes, the numeric
    /// compatibility entry. Direct wasm consumers keep the 0/1 result and
    /// the last-error and last-source semantics, and the open runs through
    /// the same one candidate transaction the video-only entry uses: the
    /// owned bytes are claimed once, the intent is stamped before any
    /// validation, and one preparation feeds the shared pipeline. No
    /// second intent and no second preparation.
    #[wasm_bindgen(js_name = video_open)]
    pub async fn video_open(ticket: u32, len: u32, uid: String, bits_stored: u32) -> u32 {
        let input = super::OwnedInput::Raw {
            uid,
            bits_stored: u16::try_from(bits_stored).unwrap_or(0),
        };
        let outcome = async {
            let (intent, bytes) = super::claim_owned(ticket, len)?;
            super::open_claimed(intent, bytes, &input, super::Destination::Library).await
        }
        .await;
        match outcome {
            Ok(_) => {
                super::clear_refusal();
                1
            }
            Err(refusal) => {
                super::record_open_refusal(&refusal);
                0
            }
        }
    }

    /// Open one owned input, raw stream, Part 10 instance, or DICOMweb
    /// response, and resolve the operation-local UTF-8 JSON result bytes:
    /// accepted boolean, code integer, an optional safe error sentence, and
    /// on success the accepted source's actual opaque stack epoch beside
    /// its own metadata object. Kind 0 is a raw stream, kind 1 a Part 10
    /// instance whose uid and bitsStored auxiliaries must be empty and
    /// zero, because the body supplies its own, and kind 2 an owned
    /// DICOMweb envelope whose uid and bitsStored auxiliaries must also be
    /// empty and zero, because the bounded context supplies the identity.
    /// Any other kind is the named Instance refusal. The kind2 context
    /// schema the TypeScript sender writes is: `representation` exactly
    /// `uri` or `rs`, `expected` exactly the strings `study_uid`,
    /// `series_uid`, `instance_uid`, and `boundary` a string required for
    /// `rs` and forbidden, even as null, for `uri`. The bytes are claimed
    /// once under the shared intent before any validation, and the outcome
    /// is built from this operation's own result, never from the global
    /// exports after an await.
    #[wasm_bindgen(js_name = video_open_input)]
    pub async fn video_open_input(
        ticket: u32,
        len: u32,
        kind: u32,
        uid: String,
        bits_stored: u32,
    ) -> Vec<u8> {
        let outcome = async {
            let (intent, bytes) = super::claim_owned(ticket, len)?;
            let input = super::owned_input_of_kind(kind, uid, bits_stored)?;
            super::open_claimed(intent, bytes, &input, super::Destination::Library).await
        }
        .await;
        match outcome {
            Ok((epoch, metadata)) => {
                super::clear_refusal();
                super::VideoOutcome::accepted(epoch, metadata).to_json()
            }
            Err(refusal) => {
                super::record_open_refusal(&refusal);
                super::VideoOutcome::refused(refusal.code(), refusal.to_string()).to_json()
            }
        }
    }

    /// Private Folder open. Its immutable callback belongs to this candidate.
    #[wasm_bindgen(js_name = video_open_folder)]
    pub async fn video_open_folder(
        ticket: u32,
        len: u32,
        uid: String,
        bits_stored: u32,
        upload: js_sys::Function,
    ) -> Vec<u8> {
        let outcome = async {
            let (intent, bytes) = super::claim_owned(ticket, len)?;
            let input = super::owned_input_of_kind(0, uid, bits_stored)?;
            #[cfg(feature = "mpeg2-worker")]
            super::refuse_folder_mpeg2(&input)?;
            super::open_claimed(intent, bytes, &input, super::Destination::Folder(upload)).await
        }
        .await;
        match outcome {
            Ok((epoch, metadata)) => {
                super::clear_refusal();
                super::VideoOutcome::accepted(epoch, metadata).to_json()
            }
            Err(refusal) => {
                super::record_open_refusal(&refusal);
                super::VideoOutcome::refused(refusal.code(), refusal.to_string()).to_json()
            }
        }
    }

    /// Private Folder miss. History alone never answers native cache eviction.
    #[wasm_bindgen(js_name = video_show_folder)]
    pub async fn video_show_folder(index: u32, slot: u32, issue: f64) -> Vec<u8> {
        let outcome = async {
            let show = super::FolderShow::new(slot, issue)?;
            let index = usize::try_from(index).map_err(|_| super::VideoRefusal::OutOfRange)?;
            super::show(index, Some(show)).await
        }
        .await;
        super::super::folder_show_outcome(outcome)
    }

    /// The last refusal sentence, or `undefined` when there is none.
    #[wasm_bindgen(js_name = video_error)]
    pub fn video_error() -> Option<String> {
        super::last_refusal().map(|(_, sentence)| sentence)
    }

    /// The last refusal's code, 0 when there is none.
    #[wasm_bindgen(js_name = video_error_code)]
    pub fn video_error_code() -> u32 {
        super::last_refusal().map_or(0, |(code, _)| code)
    }

    /// The demuxed metadata as UTF-8 JSON. Empty when no source is open.
    #[wasm_bindgen(js_name = video_metadata)]
    pub fn video_metadata() -> Vec<u8> {
        super::metadata()
    }

    /// Show one frame by sample index. 1 committed, 0 refused.
    #[wasm_bindgen(js_name = video_show)]
    pub async fn video_show(index: u32) -> u32 {
        let Ok(index) = usize::try_from(index) else {
            return 0;
        };
        match super::show(index, None).await {
            Ok(()) => {
                super::clear_refusal();
                1
            }
            Err(refusal) => {
                let sentence = refusal.to_string();
                super::record_refusal(refusal.code(), sentence);
                0
            }
        }
    }

    /// The synchronous video query readback, the one query export. The
    /// ticket names the outstanding bulk bytes the query packet was
    /// posted through, and `len` must be those bytes' exact length. The
    /// returned bytes are the binary envelope: version 1, a global code,
    /// and zero or more rows, at most one point and one region. A
    /// foreign, missing or reused ticket, or a length mismatch on an
    /// owned ticket, is the global prefix 13 with no rows; a busy session
    /// is the global prefix 14; and every lifecycle and numeric outcome
    /// inside is its own row. The call never claims the open intent, so a
    /// query cannot supersede a candidate awaiting support, and no
    /// refusal here touches `video_error`, a wait or a decoder callback.
    #[wasm_bindgen(js_name = video_query)]
    pub fn video_query(ticket: u32, len: u32) -> Vec<u8> {
        super::video_query(ticket, len)
    }

    /// Close the decoder and drop the source. The shown frame stays.
    #[wasm_bindgen(js_name = video_release)]
    pub fn video_release() {
        super::release();
    }
}
