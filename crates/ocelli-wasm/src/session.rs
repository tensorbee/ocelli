//! One session, one outstanding bulk allocation, and the copied event drain.
//!
//! The write address and the lifetime ticket are different `u32` values.
//! This file does not read an arbitrary address and it contains no `unsafe`.
//! On a 64-bit host the write address is a counter, because a real pointer
//! does not fit in `u32`. On wasm32 the write address is the allocation's
//! address. A later allocation may reuse that address. The ticket is what
//! `commit_frame` and `apply_commands` accept, and a ticket from an earlier
//! allocation does not authorize the new one. `release_bulk` drops the
//! current ticket and publishes nothing.

use ocelli_cache::{
    CacheEvent, CacheEvents, CommittedFrame, CommittedSource, CompactSamples, ContentId, FrameKey,
    FrameLookup, ImageCache, Pressure, PressureBand, SeriesId, TelemetryEvent, TierCounters,
    TierTelemetry,
};
use ocelli_core::Stored;
use ocelli_render::{
    CpuRaster, MonoSource, PresentationMask, RasterError, RasterGrid, RasterQuality, RasterResult,
};
use ocelli_viewport::commands::{CommandError, STATE_BYTES, StackViewport};
use ocelli_viewport::presentation::{LutDescriptor, VoiFunction};
use ocelli_viewport::ring::EventRing;
use ocelli_viewport::scroll::StackSequence;
use ocelli_viewport::snapshot::{SnapshotError, VoiBinding};
use std::cell::OnceCell;
use std::rc::Rc;

/// 64 MiB. A larger `alloc` is refused and leaves any outstanding buffer.
pub const MAX_BULK_BYTES: u32 = 64 * 1024 * 1024;

/// The four integers `commit_frame` stores with the accepted bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameMeta {
    /// Viewport id. It must match the session's stack viewport.
    pub viewport: u32,
    /// Columns of the committed frame.
    pub columns: u32,
    /// Rows of the committed frame.
    pub rows: u32,
    /// Generation stored on the viewport and copied into a Presented event.
    pub generation: u32,
}

/// The wire form of the samples one commit accepts, F-325's experiment.
///
/// The form is named by the caller and never inferred from the length. A
/// wire whose length does not match the named form's rule is refused with
/// [`SessionError::Shape`] rather than reinterpreted, because a u16 wire read
/// as f32 samples is a quietly wrong pixel rather than a refusal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SampleFormat {
    /// Little-endian `f32` samples, four bytes each.
    F32,
    /// Little-endian exact unsigned integer words, two bytes each.
    U16,
}

impl SampleFormat {
    /// The bytes one sample occupies on this form's wire.
    const fn bytes_per_sample(self) -> u64 {
        match self {
            Self::F32 => 4,
            Self::U16 => 2,
        }
    }
}

/// The two wire lengths `format` admits for one extent: one or three samples
/// per pixel, narrowed to this host's `usize`, or `None` when the product
/// does not fit.
///
/// Two `u32` dimensions have a product that fits `u64`, so each product is
/// computed exactly and then checked against this host's `usize`. A product
/// that does not fit returns `None`, and the commit refuses with `Shape`.
fn wire_shape(columns: u32, rows: u32, format: SampleFormat) -> (Option<usize>, Option<usize>) {
    let pixels = u64::from(columns) * u64::from(rows);
    let sample = format.bytes_per_sample();
    let mono = pixels
        .checked_mul(sample)
        .and_then(|bytes| usize::try_from(bytes).ok());
    let rgb = pixels
        .checked_mul(3 * sample)
        .and_then(|bytes| usize::try_from(bytes).ok());
    (mono, rgb)
}

/// The little-endian words of a u16 wire, or `None` when the length is not a
/// whole number of words.
fn u16_words(bytes: &[u8]) -> Option<Vec<u16>> {
    let (words, remainder) = bytes.as_chunks::<2>();
    if !remainder.is_empty() {
        return None;
    }
    Some(words.iter().map(|word| u16::from_le_bytes(*word)).collect())
}

/// Exact identity of the currently adopted selected payload, not cache residency.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FramePayloadIdentity {
    /// Selected stack index.
    pub index: u32,
    /// Current opaque stack epoch, compared for equality only.
    pub epoch: u32,
    /// Content identity supplied by qualified cache admission.
    pub content: u64,
    /// Actual committed columns.
    pub columns: u32,
    /// Actual committed rows.
    pub rows: u32,
}

/// Why a commit wrote nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionError {
    /// No outstanding allocation, or the token is not the one `alloc` returned.
    Stale,
    /// The length is not the outstanding buffer's length.
    Length,
    /// The buffer is not one or three samples per extent pixel in the form
    /// the commit named: four bytes each for `f32`, two for `u16`.
    Shape,
    /// [`FrameMeta::viewport`] is not this session's viewport.
    Viewport,
    /// A frame names a stale stack epoch or a different selected index.
    Selection,
    /// The accepted presentation mask's wire form is refused, F-247: a mask
    /// the wire cannot decode, or one whose extent disagrees with the
    /// committed frame. Nothing was stored and the frame draws unmasked.
    Mask,
    /// The accepted VOI LUT wire is refused, F-300: a header that
    /// disagrees with its length, or an item `LutDescriptor::new` refuses,
    /// PS3.3 C.11.2.1.1. Nothing was installed.
    VoiLut,
}

#[derive(Debug)]
struct Bulk {
    ticket: u32,
    address: u32,
    bytes: Vec<u8>,
}

/// Shade used by a draw that does not name one.
///
/// Monochrome is the default. RGB is remembered only after an interleaved RGB
/// draw returns Ok. Converted is remembered only after a video draw returns
/// Ok. A refused request leaves this value unchanged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CpuShade {
    Mono,
    Rgb,
    Converted,
}

/// D-29's identity colour pair, centre 128 and width 256. LINEAR there is
/// `y = x` over `0 ..= 255`, PS3.3 C.11.2.1.2, so with invert off the window
/// is skipped and the stack's colour draws as stored.
const COLOUR_IDENTITY_CENTRE: f32 = 128.0;
const COLOUR_IDENTITY_WIDTH: f32 = 256.0;

/// The stack viewport, its one bulk slot, and its event ring.
#[derive(Debug)]
pub struct Session {
    viewport: StackViewport,
    bulk: Option<Bulk>,
    next_ticket: u32,
    #[cfg(not(target_arch = "wasm32"))]
    next_address: u32,
    last_frame: Vec<u8>,
    /// The displayed frame's samples by the cache entry's own shared handle,
    /// when a resident show put them there. `None` means the samples were
    /// committed through `remember_frame` and `stored_samples` owns them.
    /// The handle owns its samples, so a cache eviction or a replacement
    /// under the frame's key cannot change what this session draws.
    displayed: Option<CompactSamples>,
    /// The displayed samples as `Stored`. A resident show leaves this empty
    /// and materializes it on the first read, so the show and the draw that
    /// follows read the cached frame instead of restoring a plane.
    stored_samples: OnceCell<Vec<Stored>>,
    /// The plane buffer a show or a source clear moved aside instead of
    /// dropping, so the draw's materialization reuses its capacity and a
    /// colour cine of same-size frames allocates nothing after its first
    /// frame. A shared-borrow reader cannot take it and allocates one fresh
    /// plane beside it. The larger capacity wins, so a small frame never
    /// shrinks it.
    spare_plane: Vec<Stored>,
    last_meta: Option<FrameMeta>,
    adopted_payload: Option<FramePayloadIdentity>,
    ring: EventRing,
    cpu: Option<CpuRaster>,
    shade: CpuShade,
    /// Back buffer. A reduced draw occupies the prefix with a zero tail.
    cpu_rgba: Vec<u8>,
    /// Front buffer. The canvas blits this buffer.
    cpu_present: Vec<u8>,
    /// A full draw moves to the front. Only reduced draws stay in the back.
    cpu_reduced: bool,
    stack_epoch: u32,
    /// Last `snapshot` refusal. Zero after a successful snapshot.
    snapshot_code: u32,
    /// The session's own decoded frame cache. The budget is the caller's and
    /// the default is zero, which is off: a caller that never sets one gets
    /// today's behaviour exactly.
    frames: ImageCache<CommittedFrame<CompactSamples>>,
    /// The last pressure band reported through the ring. F-034's caller
    /// keeps the band so a crossing is one event and not a stream.
    last_band: PressureBand,
    /// Evictions and refusals since the previous pressure reading, F-034's
    /// `TierCounters`. Every reading takes them, so a reading resets them
    /// and the next one starts from zero.
    counters: TierCounters,
    /// The stack's keys in stored order, parsed by `configure_stack`, so a
    /// residency query or a show can name any index and not only the
    /// selected one.
    stack_keys: Vec<FrameKey>,
    /// The displayed frame's accepted presentation mask, F-247, PS3.3 C.9.2
    /// and C.7.6.11. Set by `accept_presentation_mask`, cleared at every
    /// frame commit and source clear, and restored from the cache on a
    /// resident hit. Held by reference count: the one accepted mask, shared
    /// with the raster and the cache entry, each of which holds the same
    /// handle, F-247's review pass 1 ruling. `None` draws unmasked.
    mask: Option<Rc<PresentationMask>>,
    /// Whether the drawn frame applies the accepted mask. The page's toggle
    /// owns the flag; the mask itself stays stored for a re-enable, which is
    /// the flag-only accept's toggle path.
    mask_enabled: bool,
    /// F-300. The window stage 2 held when `accept_voi_lut` installed the
    /// displayed frame's VOI LUT item, restored when the item drops. `None`
    /// while no item is installed.
    window_under_lut: Option<(f32, f32, VoiFunction)>,
    /// F-301. Whether the explicit invert reaches a colour frame. Off by
    /// default, so a colour frame draws as stored under any invert, which
    /// is the folder viewer's remote route, where colour invert is refused
    /// by name. `set_colour_invert` turns it on for the stack view.
    colour_invert: bool,
}

impl Session {
    /// Own `viewport`. No bulk allocation is outstanding.
    #[must_use]
    pub fn new(viewport: StackViewport) -> Self {
        Self {
            viewport,
            bulk: None,
            next_ticket: 0x1000_0001,
            #[cfg(not(target_arch = "wasm32"))]
            next_address: 1,
            last_frame: Vec::new(),
            displayed: None,
            stored_samples: OnceCell::new(),
            spare_plane: Vec::new(),
            last_meta: None,
            adopted_payload: None,
            ring: EventRing::new(),
            cpu: None,
            shade: CpuShade::Mono,
            cpu_rgba: Vec::new(),
            cpu_present: Vec::new(),
            cpu_reduced: false,
            stack_epoch: 0,
            colour_invert: false,
            snapshot_code: 0,
            frames: ImageCache::new(0),
            last_band: PressureBand::Low,
            counters: TierCounters::default(),
            stack_keys: Vec::new(),
            mask: None,
            mask_enabled: true,
            window_under_lut: None,
        }
    }

    /// The dedicated video session factory, the F-241 coordinator amendment
    /// of 2026-11-17.
    ///
    /// This is the initializer the actual wasm export path selects for the
    /// `video-worker` build: the bind module's `new_bind_session` calls
    /// exactly this constructor when its slot is empty, so the explicit
    /// video owner is chosen once, before any allocation or command, and a
    /// refusal here leaves no session rather than falling back to the
    /// generic identity owner. Native tests use the same entry.
    ///
    /// # Errors
    ///
    /// [`CommandError::Unavailable`] when the video constructor's nominal
    /// chain is refused, which its documented-domain inputs never cause.
    pub fn open_video(id: u16) -> Result<Self, CommandError> {
        Ok(Self::new(StackViewport::try_video(id)?))
    }

    /// The viewport commands mutate.
    #[must_use]
    pub const fn viewport(&self) -> &StackViewport {
        &self.viewport
    }

    /// The displayed samples as little-endian f32 bytes, the bytes the last
    /// successful f32 commit accepted. Empty before a commit. A u16 commit
    /// answers its words expanded to f32, four bytes per sample.
    ///
    /// On a little-endian host this is a zero-copy view of the stored
    /// samples. On a big-endian host, or when the raw bytes were not a
    /// multiple of four, it is the retained raw mirror. A resident show
    /// leaves the samples in the cache's shared handle, so this call
    /// materializes them before it answers.
    #[must_use]
    pub fn last_frame(&self) -> &[u8] {
        let samples = self.stored_samples();
        if samples.is_empty() {
            return &self.last_frame;
        }
        match Stored::as_le_bytes(samples) {
            Some(bytes) => bytes,
            None => &self.last_frame,
        }
    }

    /// The displayed frame's sample count.
    ///
    /// Read from the shared handle when there is one, so a length query
    /// does not materialize a compact frame's plane.
    fn displayed_sample_count(&self) -> usize {
        match &self.displayed {
            Some(samples) => samples.len(),
            None => self.stored_samples().len(),
        }
    }

    /// Metadata accepted by the last successful commit.
    #[must_use]
    pub const fn last_meta(&self) -> Option<FrameMeta> {
        self.last_meta
    }

    /// Whether this video source has committed samples for its selected
    /// frame: the converted route's RGB triples, and, in the mpeg2 build,
    /// a MONOCHROME2 video's one-sample Y plane. Scroll and source
    /// replacement clear this state independently of decoder history.
    #[cfg(all(feature = "video-worker", any(target_arch = "wasm32", test)))]
    pub(crate) fn has_committed_video_frame(&self, index: u32, epoch: u32) -> bool {
        if epoch == 0 || epoch != self.stack_epoch || self.viewport.scroll().index() != Some(index)
        {
            return false;
        }
        let Some(meta) = self.last_meta else {
            return false;
        };
        let pixels = usize::try_from(meta.columns).ok().and_then(|columns| {
            usize::try_from(meta.rows)
                .ok()
                .and_then(|rows| columns.checked_mul(rows))
        });
        // Slice D, mpeg2 build only: a one-sample payload is a MONOCHROME2
        // video frame's committed Y plane, one exact f32 per pixel, and it
        // counts as committed, so the held-frame shortcut and the query
        // adapter qualify it the way every colour source is qualified. The
        // plain build compiles HEAD's three-sample predicate alone below.
        #[cfg(feature = "mpeg2-worker")]
        if pixels.is_some_and(|pixels| pixels > 0 && self.displayed_sample_count() == pixels) {
            return meta.viewport == u32::from(self.viewport.id());
        }
        let samples = pixels.and_then(|pixels| pixels.checked_mul(3));
        meta.viewport == u32::from(self.viewport.id())
            && samples.is_some_and(|count| count > 0 && self.displayed_sample_count() == count)
    }

    /// Reserve `len` bytes and return the write address.
    ///
    /// `0` means refused and no slot was created. A second call while one
    /// allocation is outstanding returns `0` and keeps the first. The
    /// authorization for the slot is [`Self::bulk_ticket`], not this address.
    #[must_use]
    pub fn alloc(&mut self, len: u32) -> u32 {
        if self.bulk.is_some() || len > MAX_BULK_BYTES {
            return 0;
        }
        let Ok(size) = usize::try_from(len) else {
            return 0;
        };
        let bytes = vec![0_u8; size];
        let address = self.address_for(&bytes);
        if address == 0 {
            return 0;
        }
        let ticket = self.fresh_ticket();
        self.bulk = Some(Bulk {
            ticket,
            address,
            bytes,
        });
        address
    }

    /// Lifetime ticket for the outstanding allocation. `0` when there is none.
    #[must_use]
    pub const fn bulk_ticket(&self) -> u32 {
        match &self.bulk {
            Some(bulk) => bulk.ticket,
            None => 0,
        }
    }

    /// The outstanding bytes at `address`, so a native test can fill them.
    /// Wasm fills the same bytes through the write address.
    pub fn bulk_mut(&mut self, address: u32) -> Option<&mut [u8]> {
        let bulk = self.bulk.as_mut()?;
        if address == 0 || bulk.address != address {
            return None;
        }
        Some(bulk.bytes.as_mut_slice())
    }

    /// Accept the outstanding bytes when `ticket` and `len` match, then drop
    /// the slot. A mismatched length or viewport drops that slot. A ticket
    /// that is not the outstanding one leaves the slot in place. A second
    /// commit, with nothing outstanding, returns [`SessionError::Stale`] and
    /// does not clear the last accepted frame.
    ///
    /// # Errors
    ///
    /// [`SessionError::Stale`], [`SessionError::Length`], or
    /// [`SessionError::Viewport`], or [`SessionError::Shape`].
    pub fn commit_frame(
        &mut self,
        ticket: u32,
        len: u32,
        meta: FrameMeta,
    ) -> Result<(), SessionError> {
        if !self.ticket_is_current(ticket) {
            return Err(SessionError::Stale);
        }
        if !self.viewport.scroll().is_empty() {
            let _released = self.release_bulk(ticket);
            return Err(SessionError::Selection);
        }
        self.commit_current_frame(ticket, len, meta, SampleFormat::F32)
            .map(|_words| ())
    }

    /// Commit only the selected immutable frame in the currently installed stack.
    ///
    /// # Errors
    /// [`SessionError`] for a foreign ticket, length, viewport or stale selection.
    pub fn commit_selected_frame(
        &mut self,
        ticket: u32,
        len: u32,
        meta: FrameMeta,
        index: u32,
        epoch: u32,
    ) -> Result<(), SessionError> {
        self.commit_selected_frame_with_format(ticket, len, meta, index, epoch, SampleFormat::F32)
            .map(|_words| ())
    }

    /// Commit one selected frame of `format`'s wire and hand back the u16
    /// words when the wire was the compact one.
    ///
    /// The selection rule is `commit_selected_frame`'s. A u16 wire's words
    /// are the shared handle the display and the cache entry both hold, so
    /// the caller builds the entry without a second pass or a copy, and a
    /// f32 wire hands back none.
    fn commit_selected_frame_with_format(
        &mut self,
        ticket: u32,
        len: u32,
        meta: FrameMeta,
        index: u32,
        epoch: u32,
        format: SampleFormat,
    ) -> Result<Option<Rc<Vec<u16>>>, SessionError> {
        if !self.ticket_is_current(ticket) {
            return Err(SessionError::Stale);
        }
        if epoch == 0 || epoch != self.stack_epoch || self.viewport.scroll().index() != Some(index)
        {
            let _released = self.release_bulk(ticket);
            return Err(SessionError::Selection);
        }
        self.commit_current_frame(ticket, len, meta, format)
    }

    /// F-301. Let the explicit invert reach colour frames, or stop it. Off
    /// is the default and draws colour as stored. The flag is read at the
    /// next colour draw and draws nothing itself.
    pub fn set_colour_invert(&mut self, enabled: bool) {
        self.colour_invert = enabled;
    }

    /// Install 16-byte little-endian FrameKeys and return a nonzero epoch.
    ///
    /// # Errors
    /// [`SessionError::Stale`] or [`SessionError::Length`]. Refusal is atomic.
    pub fn configure_stack(&mut self, ticket: u32, len: u32) -> Result<u32, SessionError> {
        if !self.ticket_is_current(ticket) {
            return Err(SessionError::Stale);
        }
        let Some(bulk) = self.bulk.take() else {
            return Err(SessionError::Stale);
        };
        if len == 0
            || usize::try_from(len).ok() != Some(bulk.bytes.len())
            || !bulk.bytes.len().is_multiple_of(16)
        {
            return Err(SessionError::Length);
        }
        let mut keys = Vec::with_capacity(bulk.bytes.len() / 16);
        for chunk in bulk.bytes.chunks_exact(16) {
            let series = u64::from_le_bytes(
                chunk
                    .get(..8)
                    .ok_or(SessionError::Length)?
                    .try_into()
                    .map_err(|_| SessionError::Length)?,
            );
            let instance = u32::from_le_bytes(
                chunk
                    .get(8..12)
                    .ok_or(SessionError::Length)?
                    .try_into()
                    .map_err(|_| SessionError::Length)?,
            );
            let frame = u32::from_le_bytes(
                chunk
                    .get(12..16)
                    .ok_or(SessionError::Length)?
                    .try_into()
                    .map_err(|_| SessionError::Length)?,
            );
            keys.push(FrameKey::new(SeriesId(series), instance, frame));
        }
        self.viewport.replace_stack(StackSequence::new(&keys));
        self.stack_keys = keys;
        self.stack_epoch = next_nonzero(self.stack_epoch);
        self.clear_selected_source();
        self.note_command_changed();
        Ok(self.stack_epoch)
    }

    /// Cache one frame of the current epoch under the stack key at `index`
    /// without displaying it, F-301's prefetch.
    ///
    /// The ticketed slot is consumed. The frame is admitted under the same
    /// rules `commit_current_frame` uses, a nonzero current epoch, this
    /// session's viewport and one or three f32 samples per pixel, and goes
    /// into the frame cache exactly as `commit_cached_frame` would put it
    /// there. Nothing displayed changes: the committed samples, the adopted
    /// payload, the mask, the VOI LUT item, the selection, the generation
    /// and the drawn bytes all stay, so nothing publishes. A cache whose
    /// budget is zero is off and keeps nothing. The cache's own admission
    /// may still refuse or evict, and those events leave through the ring.
    ///
    /// F-324. A resident entry under the same key that answers for the same
    /// content id and extent keeps its presentation state: the new samples
    /// replace the old and the entry's mask and VOI LUT item are attached to
    /// the new value by their shared handles, so a later resident show
    /// restores them and the charge stays the old entry's. The state belongs
    /// to the content id and extent, so a frame from other bytes or another
    /// extent takes none of it. The insert is unchanged: a same-content
    /// re-cache still displaces and still emits `Displaced`.
    ///
    /// # Errors
    ///
    /// [`SessionError::Stale`] for a ticket that is not the outstanding
    /// one, [`SessionError::Length`], [`SessionError::Viewport`],
    /// [`SessionError::Shape`], and [`SessionError::Selection`] for a zero
    /// or stale epoch or an index outside the stack.
    pub fn cache_frame(
        &mut self,
        ticket: u32,
        len: u32,
        meta: FrameMeta,
        index: u32,
        epoch: u32,
        content: u64,
    ) -> Result<(), SessionError> {
        self.cache_frame_with_format(ticket, len, meta, index, epoch, content, SampleFormat::F32)
    }

    /// Cache one prefetched frame from a u16 wire, F-325's experiment.
    ///
    /// Every `u16` is the exact value `new_compact` admits, so the cache
    /// entry is built from the words themselves and no eligibility pass
    /// runs: the prefetch reads two bytes per sample and writes one word per
    /// sample, and no `Stored` plane is materialized because nothing is
    /// displayed. The shape rule is the f32 prefetch's with two bytes per
    /// sample: one or three words per extent pixel. A wire of any other
    /// length is refused with [`SessionError::Shape`].
    ///
    /// The prefetch runs `cache_frame`'s own body, so F-324's carry reaches
    /// this arm unchanged: a resident entry under the same key that answers
    /// for the same content id and extent keeps its mask and VOI LUT item,
    /// attached to the new value by their shared handles.
    ///
    /// # Errors
    ///
    /// [`SessionError`] as `cache_frame` refuses.
    pub fn cache_frame_u16(
        &mut self,
        ticket: u32,
        len: u32,
        meta: FrameMeta,
        index: u32,
        epoch: u32,
        content: u64,
    ) -> Result<(), SessionError> {
        self.cache_frame_with_format(ticket, len, meta, index, epoch, content, SampleFormat::U16)
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "the two prefetch forms share one body, which takes cache_frame's \
                  flat parameters and the named wire form beside them"
    )]
    fn cache_frame_with_format(
        &mut self,
        ticket: u32,
        len: u32,
        meta: FrameMeta,
        index: u32,
        epoch: u32,
        content: u64,
        format: SampleFormat,
    ) -> Result<(), SessionError> {
        if !self.ticket_is_current(ticket) {
            return Err(SessionError::Stale);
        }
        let Some(bulk) = self.bulk.take() else {
            return Err(SessionError::Stale);
        };
        if usize::try_from(len).ok() != Some(bulk.bytes.len()) {
            return Err(SessionError::Length);
        }
        if meta.viewport != u32::from(self.viewport.id()) {
            return Err(SessionError::Viewport);
        }
        if epoch == 0 || epoch != self.stack_epoch {
            return Err(SessionError::Selection);
        }
        let Some(key) = self.stack_key_at(index) else {
            return Err(SessionError::Selection);
        };
        // The commit's own shape rule in the named form: one or three
        // samples per pixel, four bytes each for f32 and two for u16.
        let (mono, rgb) = wire_shape(meta.columns, meta.rows, format);
        let actual = Some(bulk.bytes.len());
        if actual != mono && actual != rgb {
            return Err(SessionError::Shape);
        }
        if self.frames.pressure().budget == 0 {
            return Ok(());
        }
        let mut committed = match format {
            SampleFormat::F32 => {
                let samples: Vec<Stored> = bulk
                    .bytes
                    .chunks_exact(4)
                    .map(|chunk| {
                        let mut word = [0_u8; 4];
                        word.copy_from_slice(chunk);
                        Stored(f32::from_le_bytes(word))
                    })
                    .collect();
                CommittedFrame::new_compact(meta.columns, meta.rows, samples)
            }
            SampleFormat::U16 => {
                let words = u16_words(&bulk.bytes).ok_or(SessionError::Length)?;
                CommittedFrame::new_u16(meta.columns, meta.rows, Rc::new(words))
            }
        };
        // F-324. A prefetch of a frame already resident under the same key
        // replaces its samples, and the entry's presentation state belongs to
        // the same content id and extent, so it is carried over by its shared
        // handles. `peek` is the query that does not tick recency and does
        // not remove a mismatched entry. The charge is therefore the old
        // entry's, and the insert below still displaces and reports it.
        let source = CommittedSource {
            content: ContentId(content),
            columns: meta.columns,
            rows: meta.rows,
        };
        if let Some(resident) = self.frames.peek(&key, &source) {
            committed.set_mask(resident.mask_shared());
            committed.set_voi_lut(resident.voi_lut_shared());
        }
        let events = self.frames.insert(key, ContentId(content), committed);
        self.emit(&events);
        self.note_counters(&events);
        self.emit_band();
        Ok(())
    }

    /// Drop the committed frame and zero the drawn bytes, F-301's
    /// `clearCpuCanvas`.
    ///
    /// The source clear `configure_stack` runs, so the committed samples,
    /// the adopted payload, the mask and any VOI LUT item go, and a settle,
    /// an interaction or a resize after it draws nothing. The drawn and the
    /// presented buffers keep their length and read zero, so nothing
    /// allocates. The frame cache is the caller's to release and stays.
    pub fn clear_cpu_source(&mut self) {
        self.clear_selected_source();
        self.cpu_rgba.fill(0);
        self.cpu_present.fill(0);
    }

    fn clear_selected_source(&mut self) {
        self.adopted_payload = None;
        self.last_meta = None;
        self.last_frame.clear();
        stash_plane(&mut self.stored_samples, &mut self.spare_plane);
        self.displayed = None;
        // F-247. Source clearing never leaves a mask behind.
        self.clear_displayed_mask();
        // F-300. Nor a VOI LUT item, which belongs to the cleared frame.
        // The restore cannot be refused in practice, see `drop_voi_lut`.
        let _restored = self.drop_voi_lut();
        self.viewport
            .set_loading(!self.viewport.scroll().is_empty());
    }

    /// Clear the displayed frame's mask state, F-247.
    ///
    /// The session's accepted mask drops and the raster draws unmasked. The
    /// page's enable flag is not the mask: it survives, so a later accepted
    /// mask draws under the flag the page last sent.
    fn clear_displayed_mask(&mut self) {
        self.mask = None;
        if let Some(raster) = self.cpu.as_mut() {
            raster.set_mask(None);
        }
    }

    fn commit_current_frame(
        &mut self,
        ticket: u32,
        len: u32,
        meta: FrameMeta,
        format: SampleFormat,
    ) -> Result<Option<Rc<Vec<u16>>>, SessionError> {
        if !self.ticket_is_current(ticket) {
            return Err(SessionError::Stale);
        }
        let Some(bulk) = self.bulk.take() else {
            return Err(SessionError::Stale);
        };
        let Ok(size) = usize::try_from(len) else {
            return Err(SessionError::Length);
        };
        if size != bulk.bytes.len() {
            return Err(SessionError::Length);
        }
        if meta.viewport != u32::from(self.viewport.id()) {
            return Err(SessionError::Viewport);
        }
        // Two u32 dimensions have a product that fits u64. Check each byte
        // product the named form admits separately before narrowing to this
        // host's usize. This also refuses a payload that is not a whole
        // number of the form's samples at admission: four-byte slots for
        // f32, two-byte words for u16.
        let (mono_bytes, rgb_bytes) = wire_shape(meta.columns, meta.rows, format);
        let actual = Some(bulk.bytes.len());
        if actual != mono_bytes && actual != rgb_bytes {
            return Err(SessionError::Shape);
        }
        self.adopted_payload = None;
        // F-247. A frame commit clears the session mask before the new
        // frame's mask arrives, so a new frame never shows the previous
        // frame's mask and an omitted mask leaves it unmasked.
        self.clear_displayed_mask();
        // F-300. The same for the VOI LUT item: a table belongs to its
        // frame, and the new frame's own item, if it has one, arrives
        // through `accept_voi_lut` after this commit.
        let _restored = self.drop_voi_lut();
        let words = match format {
            SampleFormat::F32 => {
                self.remember_frame(&bulk.bytes);
                None
            }
            SampleFormat::U16 => Some(self.remember_u16_frame(&bulk.bytes)?),
        };
        self.last_meta = Some(meta);
        self.viewport.set_loading(false);
        self.adopt_cpu_source(meta.generation);
        Ok(words)
    }

    /// Move the session frame cache's budget and emit the evictions, then
    /// one budget-changed event, then a pressure event if the band crossed.
    ///
    /// F-034's order: the caller emits the returned evictions first and a
    /// `BudgetChanged` after them. The count and byte total on the event are
    /// the evictions this call returned. Returns 1.
    pub fn set_frame_budget(&mut self, bytes: u32) -> u32 {
        let budget = usize::try_from(bytes).unwrap_or(0);
        let events = self.frames.set_budget(budget);
        let mut evicted = 0_u32;
        let mut evicted_bytes = 0_u64;
        for event in events.events() {
            if let CacheEvent::Evicted { bytes: left, .. } = *event {
                evicted = evicted.saturating_add(1);
                evicted_bytes =
                    evicted_bytes.saturating_add(u64::try_from(left).unwrap_or(u64::MAX));
            }
        }
        self.emit(&events);
        self.note_counters(&events);
        let pressure = self.frames.pressure();
        let changed = TelemetryEvent::BudgetChanged {
            tier: pressure.tier,
            budget: pressure.budget,
            evicted,
            evicted_bytes,
            dropped: self.ring.dropped(),
        };
        self.ring.push_with_seq(|seq| changed.encode(seq));
        self.emit_band();
        1
    }

    /// Commit the selected frame of the current epoch and cache it under
    /// the stack key at `index` with `content` naming the bytes.
    ///
    /// The refusal is `commit_selected_frame`'s, and a refused commit
    /// caches nothing. A commit whose sample count is zero, or a cache
    /// whose budget is zero, is displayed and not cached.
    ///
    /// # Errors
    ///
    /// [`SessionError`] as `commit_selected_frame` refuses.
    pub fn commit_cached_frame(
        &mut self,
        ticket: u32,
        len: u32,
        meta: FrameMeta,
        index: u32,
        epoch: u32,
        content: u64,
    ) -> Result<(), SessionError> {
        self.commit_selected_frame(ticket, len, meta, index, epoch)?;
        self.cache_committed_frame(index, meta, content, None);
        self.adopted_payload = Some(FramePayloadIdentity {
            index,
            epoch,
            content,
            columns: meta.columns,
            rows: meta.rows,
        });
        Ok(())
    }

    /// Commit the selected frame of the current epoch from a u16 wire and
    /// cache it under the stack key at `index` with `content` naming it,
    /// F-325's experiment.
    ///
    /// Every `u16` is the exact value `new_compact` admits, so the cache
    /// entry is built from the wire's own words with no eligibility pass:
    /// the commit reads two bytes per sample once and wraps the words in the
    /// one `Rc` the display and the cache entry share. It writes no `Stored`
    /// plane. The display holds the compact handle, and a draw reads it
    /// through `MonoSource::Compact`, whose `f32::from(word)` is the exact
    /// value the f32 wire carried, so the drawn bytes are the ones a draw of
    /// the f32 commit's plane writes. A reader that asks for the decoded
    /// plane materializes it on first use, [`Self::stored_samples`]. The
    /// shape rule is the f32 commit's with two bytes per sample: one or
    /// three words per extent pixel, and any other length is refused with
    /// [`SessionError::Shape`].
    ///
    /// The refusal is `commit_cached_frame`'s, and a refused commit caches
    /// nothing.
    ///
    /// # Errors
    ///
    /// [`SessionError`] as `commit_cached_frame` refuses, including `Shape`
    /// for a wire that is not `pixels * 2` or `pixels * 6` bytes.
    pub fn commit_cached_frame_u16(
        &mut self,
        ticket: u32,
        len: u32,
        meta: FrameMeta,
        index: u32,
        epoch: u32,
        content: u64,
    ) -> Result<(), SessionError> {
        let words = self.commit_selected_frame_with_format(
            ticket,
            len,
            meta,
            index,
            epoch,
            SampleFormat::U16,
        )?;
        self.cache_committed_frame(index, meta, content, words);
        self.adopted_payload = Some(FramePayloadIdentity {
            index,
            epoch,
            content,
            columns: meta.columns,
            rows: meta.rows,
        });
        Ok(())
    }

    /// Insert the just-committed samples under the stack key at `index`.
    ///
    /// The samples exist only when the commit produced a whole frame, a
    /// multiple of four bytes for the f32 wire or of two for the u16 wire,
    /// and a budget of zero is a cache that is off. Both leave the display as
    /// the commit made it and emit nothing.
    ///
    /// `words` are the u16 wire's own words when the commit was the compact
    /// one, held by the same `Rc` the display now holds, so the entry takes
    /// that handle instead of running the eligibility pass over a plane the
    /// commit no longer writes.
    fn cache_committed_frame(
        &mut self,
        index: u32,
        meta: FrameMeta,
        content: u64,
        words: Option<Rc<Vec<u16>>>,
    ) {
        if self.displayed_sample_count() == 0 || self.frames.pressure().budget == 0 {
            return;
        }
        let Some(key) = self.stack_key_at(index) else {
            return;
        };
        let committed = match words {
            Some(words) => CommittedFrame::new_u16(meta.columns, meta.rows, words),
            None => {
                let samples = self.stored_samples().to_vec();
                CommittedFrame::new_compact(meta.columns, meta.rows, samples)
            }
        };
        let events = self.frames.insert(key, ContentId(content), committed);
        self.emit(&events);
        self.note_counters(&events);
        self.emit_band();
    }

    /// The stack's key at `index`, or `None` when the index is out of range
    /// or wider than a `usize`.
    fn stack_key_at(&self, index: u32) -> Option<FrameKey> {
        let index = usize::try_from(index).ok()?;
        self.stack_keys.get(index).copied()
    }

    /// Whether the frame identity names the current displayed commit, F-247.
    ///
    /// The same triple `commit_cached_frame` committed under: the selected
    /// stack index, the stack epoch it committed at and the content id its
    /// bytes carry. A source change before an accept answers false.
    /// The displayed commit's `(index, epoch, content)` under the current
    /// stack epoch, F-300.
    fn displayed_identity(&self) -> Option<(u32, u32, u64)> {
        self.adopted_payload
            .filter(|shown| shown.epoch != 0 && shown.epoch == self.stack_epoch)
            .map(|shown| (shown.index, shown.epoch, shown.content))
    }

    fn displays_identity(&self, index: u32, epoch: u32, content: u64) -> bool {
        match self.adopted_payload {
            Some(displayed) => {
                displayed.index == index
                    && displayed.epoch == epoch
                    && displayed.content == content
                    && epoch != 0
                    && epoch == self.stack_epoch
            }
            None => false,
        }
    }

    /// Apply the session's mask state to the raster, F-247.
    ///
    /// The flag decides: an enabled session applies the accepted mask, a
    /// disabled one draws unmasked and keeps the mask stored for the
    /// re-enable. No bytes move either way.
    fn apply_mask_to_raster(&mut self) {
        // The handle is shared, not copied: the raster draws the same mask
        // allocation the session and the cache entry hold.
        let applied = if self.mask_enabled {
            self.mask.clone()
        } else {
            None
        };
        if let Some(raster) = self.cpu.as_mut() {
            raster.set_mask(applied);
        }
    }

    /// Accept the displayed frame's presentation mask, F-247, PS3.3 C.9.2
    /// and C.7.6.11.
    ///
    /// `ticket` names the outstanding bulk slot that carries the mask's
    /// wire form, or 0 for the flag-only form, the page toggle's path, which
    /// sends no mask bytes and changes only the enable flag. A nonzero
    /// ticket accepts a wire-form mask over the ticketed bulk slot after
    /// the frame commit: the frame identity must name the current displayed
    /// commit, the same triple `commit_cached_frame` committed under, and
    /// the mask's extent must equal the committed frame's pixel count. A
    /// source change before the accept returns `Stale` and preserves the
    /// new source's cleared mask state. A refused mask stores nothing, so
    /// the just-committed frame draws unmasked. A repeated identical accept
    /// of the same frame is a no-op. The accepted mask charges the cached
    /// entry beside its samples: the cached entry that answers for the
    /// displayed frame, by content id and extent, is removed, carries the
    /// mask and reinserts under the same key, emitting the ordinary
    /// admission events, so a mask growth past the budget evicts or refuses
    /// with the displayed masked frame still usable but uncached, and an
    /// already evicted entry creates no unrelated one. An entry a prefetch
    /// replaced under that key with other content or another extent is left
    /// untouched: it keeps its own identity and its own pixels and is never
    /// relabelled as the displayed frame.
    ///
    /// Returns 1 on every accepted or applied call.
    ///
    /// # Errors
    ///
    /// [`SessionError::Stale`] when the identity does not name the displayed
    /// commit or the ticket is not the outstanding slot's,
    /// [`SessionError::Length`] when the wire length is not the outstanding
    /// buffer's, [`SessionError::Mask`] when the wire form is refused.
    pub fn accept_presentation_mask(
        &mut self,
        ticket: u32,
        len: u32,
        enable: bool,
        index: u32,
        epoch: u32,
        content: u64,
    ) -> Result<u32, SessionError> {
        let identity_ok = self.displays_identity(index, epoch, content);
        // The flag-only form never consumes a foreign slot and never
        // changes cached bytes.
        if ticket == 0 {
            if !identity_ok {
                return Err(SessionError::Stale);
            }
            self.mask_enabled = enable;
            self.apply_mask_to_raster();
            return Ok(1);
        }
        if !identity_ok {
            // A nonzero-ticket accept consumes the caller's slot whenever
            // it is the outstanding one, so a refusal never strands the
            // allocation and the next commit's alloc still answers.
            if self.ticket_is_current(ticket) {
                self.bulk = None;
            }
            return Err(SessionError::Stale);
        }
        if !self.ticket_is_current(ticket) {
            return Err(SessionError::Stale);
        }
        let Some(bulk) = self.bulk.take() else {
            return Err(SessionError::Stale);
        };
        let Ok(size) = usize::try_from(len) else {
            return Err(SessionError::Length);
        };
        if size != bulk.bytes.len() {
            return Err(SessionError::Length);
        }
        let mask = PresentationMask::decode(&bulk.bytes).map_err(|_| SessionError::Mask)?;
        let displayed = self
            .adopted_payload
            .unwrap_or_else(|| unreachable!("the identity was checked"));
        // The plan's remote bullets name the mask's extent as the committed
        // frame's own current extent, so the comparison is per axis: a mask
        // whose pixel count matches a transposed extent indexes different
        // pixels and refuses.
        if mask.columns() != displayed.columns || mask.rows() != displayed.rows {
            return Err(SessionError::Mask);
        }
        // A repeated identical accept of the same frame is a no-op: no
        // re-charge, no cache churn, no invalidate.
        if enable == self.mask_enabled && self.mask.as_deref() == Some(&mask) {
            return Ok(1);
        }
        // One allocation: the session, the raster and the cache entry all
        // hold this handle, and the cache charges the one holding.
        let mask = Rc::new(mask);
        self.mask = Some(mask.clone());
        self.mask_enabled = enable;
        self.apply_mask_to_raster();
        // The cache charge follows the acceptance. An entry that was
        // already evicted stays gone: no unrelated entry is created under
        // the displayed frame's key. An entry a prefetch replaced under
        // that key with other bytes keeps its own identity and its own
        // pixels: only the entry that answers for the displayed content
        // and extent carries the mask, so a replacement is never relabelled
        // as the displayed frame and never answers a later resident show.
        if let Some(key) = self.stack_key_at(index) {
            let source = CommittedSource {
                content: ContentId(content),
                columns: displayed.columns,
                rows: displayed.rows,
            };
            if self.frames.is_resident(&key, &source)
                && let Some(mut frame) = self.frames.remove(&key)
            {
                frame.set_mask(self.mask.clone());
                let events = self.frames.insert(key, ContentId(content), frame);
                self.emit(&events);
                self.note_counters(&events);
                self.emit_band();
            }
        }
        Ok(1)
    }

    /// Accept the displayed frame's VOI LUT Sequence item, F-300, PS3.3
    /// C.11.2, or drop the installed one.
    ///
    /// A table belongs to its frame, and the session enforces that. `enable`
    /// true installs the item the ticketed bulk slot carries as the decode
    /// module's VOI LUT wire, little-endian `[u32 declared entry count][i32
    /// first mapped][u32 bits][u32 n][f32; n]`, as stage 2, after the frame
    /// commit the identity names, the `accept_presentation_mask` precedent.
    /// The item is also kept on the cache entry that answers for that
    /// frame, by content id and extent, as the F-247 mask is, so a resident
    /// show of the frame restores its own table with no further message.
    /// An entry a prefetch replaced under that key with other content or
    /// another extent is left untouched: it keeps its own identity and its
    /// own pixels and is never relabelled as the displayed frame. The
    /// window stage 2 held is kept as the window under the item. A repeated
    /// identical accept is a no-op.
    ///
    /// `enable` false drops an installed item from stage 2 and restores the
    /// window under it. With no item installed stage 2 stays as it is. The
    /// call then clears the table on the cache entry that answers for that
    /// frame: a matching entry that held a table loses it and its charge
    /// falls by the table's bytes, a matching entry without one keeps its
    /// charge, and an absent entry or one a prefetch replaced with other
    /// content or another extent is left alone. A matching entry is removed
    /// and reinserted, so it becomes the most recently used entry, while an
    /// absent or replaced entry keeps its recency. A slot the caller passes
    /// is consumed.
    ///
    /// Every frame commit drops the installed item, and every resident show
    /// installs the shown frame's own item or drops it, so one frame's
    /// table never draws another frame. A source clear drops it too.
    ///
    /// Returns 1 on every installed, dropped or unchanged call.
    ///
    /// # Errors
    ///
    /// [`SessionError::Stale`] when the identity does not name the
    /// displayed commit or the ticket is not the outstanding slot's, for
    /// either `enable`, [`SessionError::Length`] when the wire length is not
    /// the outstanding buffer's, and [`SessionError::VoiLut`] when the wire
    /// is refused. Each consumes the caller's outstanding slot and leaves
    /// stage 2, the bitmap and the readback as they were.
    pub fn accept_voi_lut(
        &mut self,
        ticket: u32,
        len: u32,
        enable: bool,
        index: u32,
        epoch: u32,
        content: u64,
    ) -> Result<u32, SessionError> {
        if !self.displays_identity(index, epoch, content) {
            if self.ticket_is_current(ticket) {
                self.bulk = None;
            }
            return Err(SessionError::Stale);
        }
        if !enable {
            if self.ticket_is_current(ticket) {
                self.bulk = None;
            }
            self.drop_voi_lut()?;
            self.keep_voi_lut(index, content, None);
            return Ok(1);
        }
        if !self.ticket_is_current(ticket) {
            return Err(SessionError::Stale);
        }
        let Some(bulk) = self.bulk.take() else {
            return Err(SessionError::Stale);
        };
        if usize::try_from(len).ok() != Some(bulk.bytes.len()) {
            return Err(SessionError::Length);
        }
        let lut = voi_lut_from_wire(&bulk.bytes)?;
        if self.viewport.presentation().chain().voi().lut() == Some(&lut) {
            return Ok(1);
        }
        self.install_voi_lut(lut.clone())?;
        self.keep_voi_lut(index, content, Some(Rc::new(lut)));
        Ok(1)
    }

    /// Install `lut` as stage 2, keeping the window under it, F-300.
    ///
    /// The window under the item is the one already kept when another
    /// frame's item is installed, otherwise stage 2's own window. An equal
    /// item already installed changes nothing. A refusal leaves stage 2 as
    /// it was.
    fn install_voi_lut(&mut self, lut: LutDescriptor) -> Result<(), SessionError> {
        let presentation = self.viewport.presentation();
        if presentation.chain().voi().lut() == Some(&lut) {
            return Ok(());
        }
        let under = match self.window_under_lut {
            Some(kept) => kept,
            None => presentation
                .chain()
                .voi()
                .window()
                .ok_or(SessionError::VoiLut)?,
        };
        self.viewport
            .install_voi_lut(lut)
            .map_err(|_| SessionError::VoiLut)?;
        self.window_under_lut = Some(under);
        // F-325, belt and braces. The new item's descriptor has a fresh
        // unique identity, so `prepare_table` would clear the table anyway.
        // Keeping this call makes the mutation site self-contained even if a
        // future identity change stops naming the descriptor by its id.
        if let Some(raster) = self.cpu.as_mut() {
            raster.invalidate_table();
        }
        self.note_command_changed();
        Ok(())
    }

    /// Keep `lut` on the cache entry of the displayed frame at `index`,
    /// F-300, the F-247 mask's remove, attach and reinsert, so the budget
    /// charges the table beside the samples it belongs to. An entry already
    /// evicted stays gone. Only the entry that answers for the displayed
    /// content and extent carries the table: an entry a prefetch replaced
    /// under that key with other bytes keeps its own identity and its own
    /// pixels and is left untouched.
    fn keep_voi_lut(&mut self, index: u32, content: u64, lut: Option<Rc<LutDescriptor>>) {
        let Some(displayed) = self
            .adopted_payload
            .filter(|shown| shown.index == index && shown.content == content)
        else {
            return;
        };
        let Some(key) = self.stack_key_at(index) else {
            return;
        };
        let source = CommittedSource {
            content: ContentId(content),
            columns: displayed.columns,
            rows: displayed.rows,
        };
        if !self.frames.is_resident(&key, &source) {
            return;
        }
        // `is_resident` just peeked this entry, so the remove cannot miss.
        let Some(mut frame) = self.frames.remove(&key) else {
            return;
        };
        frame.set_voi_lut(lut);
        let events = self.frames.insert(key, ContentId(content), frame);
        self.emit(&events);
        self.note_counters(&events);
        self.emit_band();
    }

    /// Make stage 2 the shown frame's own item, or its window when it has
    /// none, F-300. A table that cannot be installed is never left as
    /// another frame's: the installed item is dropped instead. No public
    /// call sequence reaches that drop with an item installed, since a
    /// selection change clears it and a same-index show hits the displayed
    /// frame's own entry, which holds the item.
    fn show_voi_lut(&mut self, lut: Option<Rc<LutDescriptor>>) {
        let installed = match lut {
            Some(lut) => self.install_voi_lut(LutDescriptor::clone(&lut)),
            None => Err(SessionError::VoiLut),
        };
        if installed.is_err() {
            let _restored = self.drop_voi_lut();
        }
    }

    /// Drop an installed VOI LUT item and restore the window under it,
    /// F-300. Nothing installed changes nothing.
    ///
    /// The restore rebuilds the chain the item was installed over, with the
    /// same photometric interpretation and evidence and the window that
    /// chain already held, so it cannot be refused in practice. If it were,
    /// the item stays installed and the call names the refusal.
    fn drop_voi_lut(&mut self) -> Result<(), SessionError> {
        let Some((center, width, function)) = self.window_under_lut else {
            // A table with no window kept under it cannot be dropped, and
            // the call never reports a drop it did not make.
            if self.viewport.presentation().chain().voi().lut().is_some() {
                return Err(SessionError::VoiLut);
            }
            return Ok(());
        };
        self.viewport
            .remove_voi_lut(center, width, function)
            .map_err(|_| SessionError::VoiLut)?;
        self.window_under_lut = None;
        // F-325, belt and braces. Stage 2 is a window now, so its identity
        // already differs from the removed item's. Keeping this call makes
        // the mutation site self-contained even if a future identity change
        // stops naming the descriptor by its id.
        if let Some(raster) = self.cpu.as_mut() {
            raster.invalidate_table();
        }
        self.note_command_changed();
        Ok(())
    }

    /// Whether the stack key at `index` holds a frame committed from bytes
    /// whose identity is `content` at `columns` by `rows`.
    ///
    /// A query is not a use: it moves no recency and removes no mismatch.
    /// A stale epoch answers false.
    #[must_use]
    pub fn frame_resident(
        &self,
        index: u32,
        epoch: u32,
        content: u64,
        columns: u32,
        rows: u32,
    ) -> bool {
        if epoch == 0 || epoch != self.stack_epoch {
            return false;
        }
        let Some(key) = self.stack_key_at(index) else {
            return false;
        };
        self.frames.is_resident(
            &key,
            &CommittedSource {
                content: ContentId(content),
                columns,
                rows,
            },
        )
    }

    /// Show the cached frame under the stack key at `index` when it answers
    /// for `content` at `columns` by `rows`.
    ///
    /// `index` must be the viewport's selected one, the same rule
    /// `commit_selected_frame` commits under, because the displayed frame is
    /// the slice the state, the scroll bar and any measurement say it is. A
    /// different index is the [`SessionError::Selection`] refusal with
    /// nothing drawn and the loading flag as it was. A match adopts the
    /// frame exactly as `commit_current_frame` does, with generation 0. A
    /// mismatch is F-224's stale removal and leaves the displayed frame
    /// unchanged. A miss changes nothing. Returns 1 when the frame was
    /// shown and 0 on a miss, a stale entry or a wrong epoch.
    ///
    /// # Errors
    ///
    /// [`SessionError::Selection`] when `index` is not the selected index.
    pub fn show_resident(
        &mut self,
        index: u32,
        epoch: u32,
        content: u64,
        columns: u32,
        rows: u32,
    ) -> Result<u32, SessionError> {
        if epoch == 0 || epoch != self.stack_epoch {
            return Ok(0);
        }
        if self.viewport.scroll().index() != Some(index) {
            return Err(SessionError::Selection);
        }
        let Some(key) = self.stack_key_at(index) else {
            return Ok(0);
        };
        let source = CommittedSource {
            content: ContentId(content),
            columns,
            rows,
        };
        let mut shown_lut = None;
        let shown = match self.frames.get(&key, &source) {
            FrameLookup::Hit(frame) => {
                // The shown samples stay in the cache entry's shared handle,
                // so a show copies no sample. `stored_samples` is left empty
                // and materializes only if a reader asks for the decoded
                // plane. The plane the previous draw materialized moves into
                // `spare_plane`, so its capacity survives the show and a
                // colour cine of same-size frames allocates nothing after
                // its first frame. The handle owns the samples, so a later
                // eviction or a replacement under the key cannot change what
                // this session draws: it draws the frame it was shown.
                self.displayed = Some(frame.samples_shared());
                stash_plane(&mut self.stored_samples, &mut self.spare_plane);
                // On little-endian the byte view of the stored plane is
                // zero-copy, so the raw mirror stays empty. On a big-endian
                // host the wire form needs a per-sample copy.
                self.last_frame.clear();
                if Stored::as_le_bytes(&[]).is_none() {
                    mirror_wire_bytes(&mut self.last_frame, self.displayed.as_ref());
                }
                self.last_meta = Some(FrameMeta {
                    viewport: u32::from(self.viewport.id()),
                    columns,
                    rows,
                    generation: 0,
                });
                self.viewport.set_loading(false);
                // F-247. The shown frame's cached mask restores without
                // decode, after the previous frame's mask cleared, so a
                // resident unmasked frame never shows the previous frame's
                // mask. An absent kept mask draws unmasked. The lead ruling
                // after the remote half's review pass 1 keeps this restore
                // out of the video build, where no session ever holds a
                // mask, and the video build clears instead, the same
                // behaviour.
                // F-300. The shown frame's own VOI LUT item, applied below.
                shown_lut = frame.voi_lut_shared();
                #[cfg(not(feature = "video-worker"))]
                {
                    let shown_mask = frame.mask_shared();
                    self.mask = shown_mask.clone();
                    if let Some(raster) = self.cpu.as_mut() {
                        let applied = if self.mask_enabled { shown_mask } else { None };
                        raster.set_mask(applied);
                    }
                }
                #[cfg(feature = "video-worker")]
                {
                    self.clear_displayed_mask();
                }
                true
            }
            FrameLookup::Stale { .. } => {
                // The removal changed what is held, so the band may have
                // crossed.
                self.emit_band();
                false
            }
            FrameLookup::Miss => false,
        };
        if shown {
            // F-300. A table belongs to its frame: the shown frame draws
            // through its own item, or through the window when it has none.
            self.show_voi_lut(shown_lut);
            self.adopt_cpu_source(0);
            self.adopted_payload = Some(FramePayloadIdentity {
                index,
                epoch,
                content,
                columns,
                rows,
            });
            Ok(1)
        } else {
            Ok(0)
        }
    }

    /// Release every cached frame of `series` and push the release event.
    ///
    /// The displayed frame is outside the cache and stays. Returns the
    /// frame count released.
    pub fn release_series(&mut self, series: u64) -> u32 {
        let events = self.frames.release_series(SeriesId(series));
        let mut released = 0_u32;
        for event in events.events() {
            if let CacheEvent::Released { frames, .. } = *event {
                released = frames;
            }
        }
        self.emit(&events);
        self.emit_band();
        released
    }

    /// Release one cached frame. The displayed frame is outside the cache
    /// and stays.
    ///
    /// Returns 1 when the frame was held and 0 when it was not. The release
    /// is the caller's own act, so no `Released` event reports it, and a
    /// pressure reading is pushed only when the band changed.
    pub fn release_frame(&mut self, series: u64, instance: u32, frame: u32) -> u32 {
        let key = FrameKey::new(SeriesId(series), instance, frame);
        if self.frames.remove(&key).is_none() {
            return 0;
        }
        self.emit_band();
        1
    }

    /// Push one pressure reading on demand. F-034: a requested reading uses
    /// the pressure event too. Returns 1.
    pub fn request_frame_pressure(&mut self) -> u32 {
        let event = self.pressure_reading();
        self.ring.push_with_seq(|seq| event.encode(seq));
        1
    }

    /// Hash the outstanding slot as the SOP Instance UID, the transfer
    /// syntax UID and the encoded bytes, and drop the slot.
    ///
    /// `uid_len` and `ts_len` are the byte lengths of the first two fields.
    /// A foreign ticket leaves the slot. Any other refusal drops it and
    /// answers `None`, which is a refusal and not an id of zero, because 0
    /// is a legitimate id.
    #[must_use]
    pub fn content_id(&mut self, ticket: u32, len: u32, uid_len: u32, ts_len: u32) -> Option<u64> {
        if !self.ticket_is_current(ticket) {
            return None;
        }
        let bulk = self.bulk.take()?;
        if usize::try_from(len).ok() != Some(bulk.bytes.len()) {
            return None;
        }
        let uid = usize::try_from(uid_len).ok()?;
        let ts = usize::try_from(ts_len).ok()?;
        let split = uid.checked_add(ts)?;
        if split > bulk.bytes.len() {
            return None;
        }
        let (uid_bytes, rest) = bulk.bytes.split_at(uid);
        let (ts_bytes, encoded) = rest.split_at(ts);
        Some(ContentId::of(uid_bytes, ts_bytes, encoded).0)
    }

    /// The frame cache's own pressure reading. Native tests, no export.
    #[must_use]
    pub fn frame_cache_pressure(&self) -> Pressure {
        self.frames.pressure()
    }

    /// Push each event in the ring in the order the cache returned them.
    fn emit(&mut self, events: &CacheEvents) {
        for event in events.events() {
            self.ring.push_with_seq(|seq| event.encode(seq));
        }
    }

    /// Compare the frame cache's band with the last one reported and push
    /// one pressure event on a crossing. F-034: the caller keeps the band.
    fn emit_band(&mut self) {
        let band = self.frames.pressure().band();
        if band == self.last_band {
            return;
        }
        self.last_band = band;
        let event = self.pressure_reading();
        self.ring.push_with_seq(|seq| event.encode(seq));
    }

    /// Fold the events one cache call returned into [`Self::counters`].
    ///
    /// F-034's `TierCounters::record` folds an `Admission`, which the
    /// session never holds: `ImageCache` converts it into `CacheEvents`
    /// first. The two arms mirror that fold, saturated the same way. A
    /// displaced value and a released series are neither an eviction nor a
    /// refusal, and a stale removal emits no event at all, so none of the
    /// three is counted.
    fn note_counters(&mut self, events: &CacheEvents) {
        for event in events.events() {
            match *event {
                CacheEvent::Evicted { bytes, .. } => {
                    self.counters.evicted = self.counters.evicted.saturating_add(1);
                    self.counters.evicted_bytes = self
                        .counters
                        .evicted_bytes
                        .saturating_add(u64::try_from(bytes).unwrap_or(u64::MAX));
                }
                CacheEvent::Refused { .. } => {
                    self.counters.refused = self.counters.refused.saturating_add(1);
                }
                CacheEvent::Displaced { .. } | CacheEvent::Released { .. } => {}
            }
        }
    }

    /// One pressure reading as F-034's event. `evicted`, `evicted_bytes`
    /// and `refused` are the counts since the previous reading, kept in
    /// [`Self::counters`] and taken here, so this reading resets them and
    /// the next one starts from zero. `entries` is the live count.
    fn pressure_reading(&mut self) -> TelemetryEvent {
        let pressure = self.frames.pressure();
        let counters = self.counters.take();
        TelemetryEvent::Pressure {
            tier: pressure.tier,
            telemetry: TierTelemetry {
                pressure,
                entries: u32::try_from(self.frames.len()).unwrap_or(u32::MAX),
                evicted: counters.evicted,
                evicted_bytes: counters.evicted_bytes,
                refused: counters.refused,
            },
        }
    }

    /// Read the outstanding buffer as one command batch.
    ///
    /// The current ticket drops the slot. Any other ticket returns 0 and
    /// leaves the slot. Success returns the command count. An empty buffer
    /// returns 0 and does not invalidate a settled CPU frame. A non-empty
    /// success does. A call with no outstanding buffer returns 0 and drops
    /// nothing.
    #[must_use]
    pub fn apply_commands(&mut self, ticket: u32, len: u32) -> u32 {
        if !self.ticket_is_current(ticket) {
            return 0;
        }
        let Some(bulk) = self.bulk.take() else {
            return 0;
        };
        let Ok(size) = usize::try_from(len) else {
            return 0;
        };
        if size != bulk.bytes.len() {
            return 0;
        }
        let previous_index = self.viewport.scroll().index();
        let applied = self
            .viewport
            .apply_commands(&bulk.bytes)
            .unwrap_or_default();
        if applied > 0 {
            if previous_index != self.viewport.scroll().index() {
                self.clear_selected_source();
            }
            self.note_command_changed();
        }
        applied
    }

    /// Apply a native frame-owned aspect/presentation transaction.
    /// A foreign bulk ticket is retained. Every own-ticket refusal consumes
    /// it and changes no camera/presentation/runtime state. Cache eviction
    /// alone cannot retire an independently adopted current payload.
    #[must_use]
    pub fn apply_frame_commands_with_aspect(
        &mut self,
        ticket: u32,
        len: u32,
        identity: FramePayloadIdentity,
        row_step: f64,
        column_step: f64,
    ) -> u32 {
        if !self.ticket_is_current(ticket) {
            return 0;
        }
        let Some(bulk) = self.bulk.take() else {
            return 0;
        };
        if usize::try_from(len).ok() != Some(bulk.bytes.len())
            || self.adopted_payload != Some(identity)
            || identity.epoch == 0
            || identity.epoch != self.stack_epoch
            || self.viewport.scroll().index() != Some(identity.index)
            || !self.last_meta.is_some_and(|meta| {
                meta.viewport == u32::from(self.viewport.id())
                    && meta.columns == identity.columns
                    && meta.rows == identity.rows
            })
            || self.displayed_sample_count() == 0
        {
            return 0;
        }
        let applied = self
            .viewport
            .apply_frame_commands_with_aspect(
                &bulk.bytes,
                identity.columns,
                identity.rows,
                row_step,
                column_step,
            )
            .unwrap_or_default();
        if applied > 0 {
            self.note_command_changed();
        }
        applied
    }

    /// Take the outstanding bytes when `ticket` is current, and drop the
    /// slot. The video open consumes the stream this way, so a large file
    /// is never copied once into the source and once beside it. A foreign
    /// ticket leaves the slot.
    #[must_use]
    pub fn take_bulk(&mut self, ticket: u32) -> Option<Vec<u8>> {
        if !self.ticket_is_current(ticket) {
            return None;
        }
        self.bulk.take().map(|bulk| bulk.bytes)
    }

    /// Drop the outstanding slot when `ticket` is current.
    ///
    /// A foreign ticket leaves the slot. Nothing is published and the last
    /// accepted frame stays. Ticket `0` is never current.
    #[must_use]
    pub fn release_bulk(&mut self, ticket: u32) -> bool {
        if !self.ticket_is_current(ticket) {
            return false;
        }
        self.bulk = None;
        true
    }

    const fn ticket_is_current(&self, ticket: u32) -> bool {
        match &self.bulk {
            Some(bulk) => ticket != 0 && ticket == bulk.ticket,
            None => false,
        }
    }

    fn fresh_ticket(&mut self) -> u32 {
        let ticket = self.next_ticket;
        self.next_ticket = next_nonzero(self.next_ticket);
        ticket
    }

    fn remember_frame(&mut self, bytes: &[u8]) {
        self.last_frame.clear();
        self.displayed = None;
        let mut stored = take_plane(&mut self.stored_samples, &mut self.spare_plane);
        stored.clear();
        if !bytes.len().is_multiple_of(4) {
            self.last_frame.extend_from_slice(bytes);
            let _ = self.stored_samples.set(stored);
            return;
        }
        let (words, _) = bytes.as_chunks::<4>();
        stored.extend(words.iter().map(|word| Stored(f32::from_le_bytes(*word))));
        // On little-endian the stored samples are the byte view. On a
        // big-endian host the raw mirror keeps the wire form.
        if Stored::as_le_bytes(&stored).is_none() {
            self.last_frame.extend_from_slice(bytes);
        }
        let _ = self.stored_samples.set(stored);
    }

    /// Admit one u16 wire as the displayed samples and return their handle.
    ///
    /// The words are wrapped once in the `Rc` that the display and the cache
    /// entry share, so the commit reads two bytes per sample and writes one
    /// word per sample and materializes no `Stored` plane. A draw then reads
    /// the compact arm, whose `f32::from(word)` is the exact value
    /// `new_compact` stores for the same word, so it writes the pixels a draw
    /// of the restored plane writes. A reader that asks for the decoded plane
    /// still gets it, materialized on first use by [`Self::stored_samples`].
    ///
    /// The handle owns its samples, so a later cache eviction or a
    /// replacement under the frame's key cannot change what this session
    /// draws.
    ///
    /// The plane the previous frame left is taken out of the once-cell and
    /// cleared, so it cannot answer a later read, and its buffer is kept in
    /// `spare_plane` when it is the larger of the two. A draw's own
    /// materialization reuses that capacity. The readers that ask for the
    /// decoded plane through a shared borrow, [`Self::stored_samples`],
    /// [`Self::last_frame`] and the video query built on them, cannot take
    /// it: they hold `&self` and `spare_plane` is a field they may not move
    /// from, so the first such read allocates one fresh plane beside the
    /// spare. That is bounded to one plane of `size_of::<Stored>()` per
    /// sample, cleared by the next commit's stash, and it is not charged,
    /// because a cache entry's `bytes()` counts its own samples, mask and table
    /// and never the session's own plane.
    ///
    /// On a little-endian host the plane's own byte view answers
    /// `last_frame`. A big-endian host mirrors the words expanded to
    /// little-endian f32 bytes, as a resident show does, so `last_frame` is
    /// four bytes per sample on every host. A wire that is not a whole number
    /// of words is refused with [`SessionError::Length`], which the caller's
    /// shape check has already made unreachable.
    fn remember_u16_frame(&mut self, bytes: &[u8]) -> Result<Rc<Vec<u16>>, SessionError> {
        let Some(words) = u16_words(bytes) else {
            return Err(SessionError::Length);
        };
        let words = Rc::new(words);
        self.displayed = Some(CompactSamples::U16(words.clone()));
        stash_plane(&mut self.stored_samples, &mut self.spare_plane);
        if Stored::as_le_bytes(&[]).is_none() {
            mirror_wire_bytes(&mut self.last_frame, self.displayed.as_ref());
        } else {
            self.last_frame.clear();
        }
        Ok(words)
    }

    fn adopt_cpu_source(&mut self, requested: u32) {
        let Some(raster) = self.cpu.as_mut() else {
            self.viewport.set_generation(requested);
            return;
        };
        let next = if requested > raster.generation() {
            requested
        } else {
            raster.generation().saturating_add(1)
        };
        raster.note_new_source(next);
        self.viewport.set_generation(next);
        self.viewport.set_refining(raster.refining());
    }

    fn note_command_changed(&mut self) {
        let Some(raster) = self.cpu.as_mut() else {
            return;
        };
        let generation = raster.begin_interaction();
        self.viewport.set_refining(raster.refining());
        self.viewport.set_generation(generation);
    }

    /// UTF-8 JSON for the camera, the display area and the presentation.
    ///
    /// An empty vector is a refusal. [`Self::snapshot_error`] names it.
    /// Scroll, flags and generation are not in the record.
    #[must_use]
    pub fn snapshot(&mut self) -> Vec<u8> {
        // F-300. An installed VOI LUT item is recorded with the frame it
        // belongs to and the window kept under it.
        let binding = match (self.displayed_identity(), self.window_under_lut) {
            (Some((index, epoch, content)), Some((center, width, function))) => Some(VoiBinding {
                index,
                epoch,
                content,
                center,
                width,
                function,
            }),
            _ => None,
        };
        match self.viewport.snapshot_bound(binding) {
            Ok(bytes) => {
                self.snapshot_code = 0;
                bytes
            }
            Err(error) => {
                self.snapshot_code = error.number();
                Vec::new()
            }
        }
    }

    /// The code from the last [`Self::snapshot`] call. Zero after a success.
    ///
    /// A restore does not change this. Its own return value is the restore code.
    #[must_use]
    pub const fn snapshot_error(&self) -> u32 {
        self.snapshot_code
    }

    /// Restore a snapshot. Zero is success. Any other value is
    /// [`ocelli_viewport::snapshot::SnapshotError::number`].
    ///
    /// A refusal leaves the viewport unchanged. A successful restore of a
    /// video session's viewport invalidates the retained draw, so the next
    /// settled frame redraws with the restored choice without any decode or
    /// video_show. Generic restore behavior is unchanged.
    #[must_use]
    pub fn restore_snapshot(&mut self, bytes: &[u8]) -> u32 {
        // F-300. A table belongs to its frame. The snapshot's item is
        // installed only when the frame it was captured on is displayed.
        // Otherwise it is stripped and the window kept under it, or for an
        // unbound item the window now on screen, takes its place.
        let displayed = self.displayed_identity();
        let fallback = self
            .window_under_lut
            .or_else(|| self.viewport.presentation().chain().voi().window());
        let had_lut = self.viewport.presentation().chain().voi().lut().is_some();
        let mut record_lut = false;
        let restored = self.viewport.restore_bound(bytes, |binding| {
            record_lut = true;
            match binding {
                Some(bound) if Some((bound.index, bound.epoch, bound.content)) == displayed => {
                    Ok(None)
                }
                Some(bound) => Ok(Some((bound.center, bound.width, bound.function))),
                None => fallback.map(Some).ok_or(SnapshotError::ChainUnavailable),
            }
        });
        match restored {
            Ok(kept) => {
                // A restore that installs, strips or replaces an item
                // changes stage 2, so the next draw redraws.
                if had_lut || record_lut {
                    self.note_command_changed();
                }
                self.window_under_lut = None;
                if let Some(bound) = kept {
                    self.window_under_lut = Some((bound.center, bound.width, bound.function));
                    let lut = self.viewport.presentation().chain().voi().lut().cloned();
                    self.keep_voi_lut(bound.index, bound.content, lut.map(Rc::new));
                }
                // F-325, belt and braces. A decoded LUT gets a fresh unique
                // identity, so a restore that replaces one already changes
                // the table key. Keeping this call makes the mutation site
                // self-contained even if a future identity change stops
                // naming the descriptor by its id.
                if let Some(raster) = self.cpu.as_mut() {
                    raster.invalidate_table();
                }
                if self.viewport.is_video() {
                    self.cpu.as_mut().map(CpuRaster::invalidate);
                }
                0
            }
            Err(error) => error.number(),
        }
    }

    /// Copy the section 17.4 readback.
    ///
    /// Returns [`STATE_BYTES`] when `out` has that length, and 0 otherwise.
    #[must_use]
    pub fn copy_state(&self, out: &mut [u8]) -> u32 {
        if self.viewport.write_state(out).is_err() {
            return 0;
        }
        u32::try_from(STATE_BYTES).unwrap_or(0)
    }

    /// Copy the ring the same way [`EventRing::copy_pending`] does.
    #[must_use]
    pub fn copy_ring(&mut self, out: &mut [u8]) -> usize {
        self.ring.copy_pending(out)
    }

    /// Own the CPU frame buffer for this CSS box. The bytes stay in the session.
    ///
    /// # Errors
    ///
    /// [`RasterError::Canvas`] or [`RasterError::Extent`] from [`CpuRaster::open`].
    pub fn bind_cpu(
        &mut self,
        css_width: f64,
        css_height: f64,
        dpr: f64,
    ) -> Result<[u32; 2], RasterError> {
        let raster = CpuRaster::open(css_width, css_height, dpr)?;
        let device = raster.device();
        let bytes = rgba_len(device)?;
        self.cpu_rgba = vec![0_u8; bytes];
        self.cpu_present = vec![0_u8; bytes];
        self.cpu = Some(raster);
        Ok(device)
    }

    /// Mark the CPU raster refining and advance its generation.
    ///
    /// # Errors
    ///
    /// [`RasterError::Canvas`] when [`Self::bind_cpu`] has not been called.
    pub fn begin_cpu_interaction(&mut self) -> Result<u32, RasterError> {
        let Some(raster) = self.cpu.as_mut() else {
            return Err(RasterError::Canvas);
        };
        let generation = raster.begin_interaction();
        self.viewport.set_refining(raster.refining());
        self.viewport.set_generation(generation);
        Ok(generation)
    }

    /// Choose a display filter for the bound CPU raster.
    ///
    /// # Errors
    /// Refuses an unbound canvas, Linear interpolation or an invalid code.
    pub fn set_filter(&mut self, code: u32) -> Result<(), RasterError> {
        self.cpu
            .as_mut()
            .ok_or(RasterError::Canvas)?
            .set_filter(code)
    }

    /// Select the CPU raster's interpolation mode, F-246.
    ///
    /// `0` is nearest and `1` is linear. The choice is a trial: it changes the
    /// next draw and marks the frame dirty only when the mode actually
    /// changes, so an identical repeat invalidates nothing and the next
    /// publication draws nothing. An invalid mode is refused before anything
    /// changes, so a refusal preserves the mode and every drawn byte. The
    /// reservation a linear draw needs precedes the draw itself, and the
    /// monochrome path samples per corner through the chain, so turning
    /// Linear on reserves no source plane.
    ///
    /// # Errors
    ///
    /// [`RasterError::Canvas`] when [`Self::bind_cpu`] has not been called.
    /// [`RasterError::Unavailable`] when `mode` is not 0 or 1.
    pub fn set_interpolation(&mut self, mode: u32) -> Result<(), RasterError> {
        let Some(raster) = self.cpu.as_mut() else {
            return Err(RasterError::Canvas);
        };
        raster.set_interpolation(mode)
    }

    /// Draw one monochrome CPU frame into the session buffer.
    ///
    /// The presentation is borrowed. Kind 6 is not written here. The canvas
    /// path publishes after the bitmap is updated, and a native caller uses
    /// [`Self::publish_cpu_frame`] for the same boundary.
    ///
    /// # Errors
    ///
    /// [`RasterError`] from the raster. A stale completion does not change
    /// refining.
    pub fn draw_cpu_mono(
        &mut self,
        stored: &[Stored],
        source: [u32; 2],
        target: [u32; 2],
        quality: RasterQuality,
    ) -> Result<RasterResult, RasterError> {
        self.draw_cpu_mono_source(MonoSource::Stored(stored), source, target, quality)
    }

    /// [`Self::draw_cpu_mono`] from either the decoded plane or the frame
    /// cache's compact form, the resident show's own source.
    fn draw_cpu_mono_source(
        &mut self,
        samples: MonoSource<'_>,
        source: [u32; 2],
        target: [u32; 2],
        quality: RasterQuality,
    ) -> Result<RasterResult, RasterError> {
        let width = usize::try_from(target[0]).map_err(|_| RasterError::Extent)?;
        let height = usize::try_from(target[1]).map_err(|_| RasterError::Extent)?;
        let needed = width
            .checked_mul(height)
            .and_then(|pixels| pixels.checked_mul(4))
            .ok_or(RasterError::Extent)?;
        let (outcome, refining, generation) = {
            let Self {
                viewport,
                cpu,
                cpu_rgba,
                ..
            } = self;
            let view = *viewport.view();
            let presentation = viewport.presentation();
            let Some(raster) = cpu.as_mut() else {
                return Err(RasterError::Canvas);
            };
            let Some(slot) = cpu_rgba.get_mut(..needed) else {
                return Err(RasterError::Extent);
            };
            let outcome = raster.raster_mono_into(
                &view,
                presentation,
                samples,
                RasterGrid { source, target },
                quality,
                slot,
            )?;
            (outcome, raster.refining(), raster.generation())
        };
        if outcome.wrote {
            self.viewport.set_refining(refining);
            self.viewport.set_generation(generation);
            self.record_presentation(outcome.extent)?;
        }
        Ok(outcome)
    }

    /// Draw stored RGB through the raster's interleaved native resolution.
    ///
    /// The source length is accepted before the RGB-only reservation, F-246.
    /// The resolution itself is built inside that draw, before the pixel loop.
    /// Kind 6 is not written here.
    ///
    /// F-301. Colour is shown as stored. When [`Self::set_colour_invert`]
    /// has turned colour invert on, the session's explicit invert
    /// applies per channel through D-29's [`CpuRaster::converted_colour_window`]
    /// at the identity pair, centre 128 and width 256, so an inverted
    /// channel draws `255 - v`, PS3.3 C.11.6.1. Invert off is the window
    /// D-29 skips, so those bytes are unchanged. The VOI window never
    /// reaches colour.
    ///
    /// # Errors
    ///
    /// [`RasterError`] from the raster. [`RasterError::Unavailable`] when the
    /// RGB resolution itself is refused. A stale completion does not write.
    pub fn draw_cpu_rgb(
        &mut self,
        stored: &[Stored],
        source: [u32; 2],
        target: [u32; 2],
        quality: RasterQuality,
    ) -> Result<RasterResult, RasterError> {
        let needed = rgba_len(target)?;
        let (outcome, refining, generation) = {
            let Self {
                viewport,
                cpu,
                cpu_rgba,
                colour_invert,
                ..
            } = self;
            let view = *viewport.view();
            let window = CpuRaster::converted_colour_window(
                COLOUR_IDENTITY_CENTRE,
                COLOUR_IDENTITY_WIDTH,
                *colour_invert && viewport.presentation().explicit_inverse(),
            )?;
            let Some(raster) = cpu.as_mut() else {
                return Err(RasterError::Canvas);
            };
            CpuRaster::accept_rgb_source(stored, source)?;
            raster.reserve_rgb_source(source[0], source[1])?;
            let Some(slot) = cpu_rgba.get_mut(..needed) else {
                return Err(RasterError::Extent);
            };
            let outcome = raster.raster_rgb_windowed_into(
                &view,
                &window,
                stored,
                RasterGrid { source, target },
                quality,
                slot,
            )?;
            (outcome, raster.refining(), raster.generation())
        };
        if outcome.wrote {
            self.viewport.set_refining(refining);
            self.viewport.set_generation(generation);
            self.record_presentation(outcome.extent)?;
        }
        Ok(outcome)
    }

    /// Draw converted video samples through the presentation seam, the
    /// coordinator amendment of 2026-11-15, under the F-241 window owner of
    /// 2026-11-17. Shape and finite-channel validation are the raster entry's
    /// own, and the final byte sink is the only clip.
    ///
    /// Converted drawing requires the explicit video owner: a session whose
    /// viewport is not the video constructor's refuses with
    /// [`RasterError::Unavailable`] before anything is drawn, and there is no
    /// generic 40/1 or identity fallback. The window is the current owner's
    /// own at draw time, read from its stored presentation and handed to the
    /// raster entry as D-29's transient colour window, so a replacement, a
    /// refused command, a scroll and a retained redraw all read the same
    /// current choice.
    fn draw_cpu_converted(
        &mut self,
        stored: &[Stored],
        source: [u32; 2],
        target: [u32; 2],
        quality: RasterQuality,
    ) -> Result<RasterResult, RasterError> {
        let needed = rgba_len(target)?;
        let (outcome, refining, generation) = {
            let Self {
                viewport,
                cpu,
                cpu_rgba,
                ..
            } = self;
            if !viewport.is_video() {
                return Err(RasterError::Unavailable);
            }
            let Some((centre, width, _)) = viewport.presentation().chain().voi().window() else {
                return Err(RasterError::Unavailable);
            };
            let window = CpuRaster::converted_colour_window(
                centre,
                width,
                viewport.presentation().explicit_inverse(),
            )?;
            let view = *viewport.view();
            let Some(raster) = cpu.as_mut() else {
                return Err(RasterError::Canvas);
            };
            let Some(slot) = cpu_rgba.get_mut(..needed) else {
                return Err(RasterError::Extent);
            };
            CpuRaster::accept_converted_source(stored, source)?;
            raster.reserve_source(source[0], source[1])?;
            let outcome = raster.raster_converted_rgb_into(
                &view,
                &window,
                stored,
                RasterGrid { source, target },
                quality,
                slot,
            )?;
            (outcome, raster.refining(), raster.generation())
        };
        if outcome.wrote {
            self.viewport.set_refining(refining);
            self.viewport.set_generation(generation);
            self.record_presentation(outcome.extent)?;
        }
        Ok(outcome)
    }

    /// Publish kind 6 for a frame that was already drawn into the session.
    ///
    /// This does not read the pixels back to the caller.
    pub fn publish_cpu_frame(&mut self, extent: [u32; 2]) -> u64 {
        self.present(extent[0], extent[1])
    }

    /// Draw the last committed samples as monochrome into the owned CPU buffer.
    ///
    /// Kind 6 is not written here. The canvas path publishes only after a
    /// successful blit. The stored-sample vector is moved aside for the draw
    /// and put back. It is not cloned. Monochrome is remembered only after
    /// this draw returns Ok.
    ///
    /// # Errors
    ///
    /// [`RasterError::Canvas`] when no frame has been committed or no raster
    /// is bound. Other [`RasterError`] values come from the draw. A refusal
    /// leaves the remembered shade unchanged.
    pub fn draw_committed_mono(&mut self) -> Result<RasterResult, RasterError> {
        let drawn = self.draw_requested(CpuShade::Mono)?;
        self.shade = CpuShade::Mono;
        Ok(drawn)
    }

    /// Draw the last committed samples as interleaved native RGB.
    ///
    /// RGB is remembered only after this draw returns Ok, including a valid
    /// idle of a compatible payload. Kind 6 is not written here.
    ///
    /// # Errors
    ///
    /// [`RasterError`] from the draw. A refusal leaves the remembered shade
    /// unchanged.
    pub fn draw_committed_rgb(&mut self) -> Result<RasterResult, RasterError> {
        let drawn = self.draw_requested(CpuShade::Rgb)?;
        self.shade = CpuShade::Rgb;
        Ok(drawn)
    }

    /// Draw the last committed samples as the video route's own converted
    /// interleaved RGB, the coordinator amendment of 2026-11-15.
    ///
    /// The samples are `map_video_planes`' output, kept unclipped in the
    /// cache and the readout. The final byte sink is the only clip, so the
    /// matrix's own rounding overshoot past 255 displays as 255 while the
    /// stored value stays above it. The converted shade is remembered like
    /// the other two, so a later interaction, settle, source replacement or
    /// resize draws the same route and never falls back to the native
    /// device-code guard.
    ///
    /// # Errors
    ///
    /// [`RasterError`] from the draw. A refusal leaves the remembered shade
    /// unchanged.
    pub fn draw_committed_video(&mut self) -> Result<RasterResult, RasterError> {
        // Slice D, mpeg2 build only: a one-sample commit is a MONOCHROME2
        // video frame, and it draws through the monochrome CPU route so
        // the window decides the display, the chain a stored monochrome
        // image takes. The converted route refuses a one-sample payload,
        // so the plain build compiles the tail below unchanged and never
        // reaches the branch.
        #[cfg(feature = "mpeg2-worker")]
        if self.committed_video_is_mono() {
            let drawn = self.draw_requested(CpuShade::Mono)?;
            self.shade = CpuShade::Mono;
            return Ok(drawn);
        }
        let drawn = self.draw_requested(CpuShade::Converted)?;
        self.shade = CpuShade::Converted;
        Ok(drawn)
    }

    /// Whether the last commit carries exactly one `f32` sample per
    /// extent pixel, the shape only a MONOCHROME2 video commit writes,
    /// slice D. No commit at all is not mono, so the caller falls through
    /// to the converted route's own canvas refusal.
    #[cfg(feature = "mpeg2-worker")]
    fn committed_video_is_mono(&self) -> bool {
        self.last_meta.is_some_and(|meta| {
            let pixels = u64::from(meta.columns) * u64::from(meta.rows);
            u64::try_from(self.displayed_sample_count()).unwrap_or(u64::MAX) == pixels
        })
    }

    /// Accept photometric code 1 as the interleaved native RGB route.
    ///
    /// Code 0 and every other code return [`RasterError::Unavailable`].
    /// Code 1 does not remember RGB and does not draw. The draw commits the
    /// shade after the payload is accepted.
    ///
    /// # Errors
    ///
    /// [`RasterError::Unavailable`] for every code other than 1.
    pub fn select_supported_color(&mut self, photometric: u32) -> Result<(), RasterError> {
        if photometric != 1 {
            return Err(RasterError::Unavailable);
        }
        Ok(())
    }

    /// Draw the committed frame at the full device extent for the current generation.
    ///
    /// The shade is the one a successful [`Self::draw_committed_mono`],
    /// [`Self::draw_committed_rgb`] or [`Self::draw_committed_video`]
    /// remembered: the video draw settles on the monochrome route for a
    /// MONOCHROME2 video's Y plane, mpeg2 build, and on the converted
    /// route for every other video source. This entry has no generation
    /// argument, so a caller cannot name a stale generation.
    ///
    /// # Errors
    ///
    /// [`RasterError`] from the draw.
    pub fn draw_settled_committed(&mut self) -> Result<RasterResult, RasterError> {
        let shade = self.shade;
        self.draw_requested(shade)
    }

    /// Begin an interaction and draw the remembered shade at the reduced extent.
    ///
    /// The reduced extent is `max(1, device / 2)` on each axis. The remembered
    /// payload is checked before the generation changes. Settlement is not
    /// recorded here.
    ///
    /// # Errors
    ///
    /// [`RasterError::Canvas`] when no frame has been committed or no raster
    /// is bound. [`RasterError::Length`] when the remembered route does not
    /// match the committed samples. That refusal does not bump the generation.
    /// Other [`RasterError`] values come from the draw.
    pub fn draw_interaction(&mut self) -> Result<RasterResult, RasterError> {
        if self.last_meta.is_none() {
            return Err(RasterError::Canvas);
        }
        let target = self.interaction_target()?;
        self.accept_committed_layout()?;
        let shade = self.shade;
        self.begin_cpu_interaction()?;
        self.draw_committed_target(shade, RasterQuality::Interacting, target)
    }

    /// RGBA of the last CPU draw. The shell does not receive this slice.
    #[must_use]
    pub fn cpu_frame(&self) -> &[u8] {
        if self.cpu_reduced {
            &self.cpu_rgba
        } else {
            &self.cpu_present
        }
    }

    /// Stored samples decoded from the last committed frame.
    ///
    /// A resident show leaves the samples in the cache's shared handle, so
    /// this call materializes the decoded plane on first use. A full-precision
    /// cached frame answers from the handle without copying. The draw does
    /// not call this. The monochrome route reads the handle directly, and the
    /// colour routes materialise a u16 handle once through the draw path.
    #[must_use]
    pub fn stored_samples(&self) -> &[Stored] {
        match &self.displayed {
            Some(CompactSamples::Full(samples)) => samples,
            Some(CompactSamples::U16(_)) => {
                let displayed = &self.displayed;
                self.stored_samples.get_or_init(|| {
                    let mut restored = Vec::new();
                    if let Some(samples) = displayed {
                        samples.restore_into(&mut restored);
                    }
                    restored
                })
            }
            None => self.stored_samples.get_or_init(Vec::new),
        }
    }

    /// Device-sized bytes the canvas blits. The shell does not receive this slice.
    #[must_use]
    pub fn presented_frame(&self) -> &[u8] {
        &self.cpu_present
    }

    /// Test-only observation of the materialized plane's buffer: the heap
    /// address and the capacity. The allocation test's point. Not an export.
    #[cfg(test)]
    fn stored_plane_buffer(&self) -> Option<(usize, usize)> {
        self.stored_samples
            .get()
            .map(|plane| (plane.as_ptr().addr(), plane.capacity()))
    }

    /// Test-only capacity of the spare plane buffer, which keeps the
    /// materialized plane's capacity across a show or a source clear. Not an
    /// export.
    #[cfg(test)]
    fn spare_plane_capacity(&self) -> usize {
        self.spare_plane.capacity()
    }

    /// Device extent of the bound raster.
    ///
    /// # Errors
    ///
    /// [`RasterError::Canvas`] when no raster is bound.
    pub fn cpu_device(&self) -> Result<[u32; 2], RasterError> {
        self.cpu
            .as_ref()
            .map(CpuRaster::device)
            .ok_or(RasterError::Canvas)
    }

    /// Reduced interaction extent for the bound device.
    ///
    /// # Errors
    ///
    /// [`RasterError::Canvas`] when no raster is bound.
    /// [`RasterError::Extent`] when the device extent is empty.
    pub fn interaction_target(&self) -> Result<[u32; 2], RasterError> {
        reduced_extent(self.cpu_device()?)
    }

    /// Replace the CPU device pixel ratio and resize the owned frame buffer
    /// only after the raster accepts the scale.
    ///
    /// # Errors
    ///
    /// [`RasterError::Canvas`] when no raster is bound or the ratio is refused.
    /// [`RasterError::Extent`] when the new buffer does not fit.
    pub fn set_cpu_device_pixel_ratio(&mut self, dpr: f64) -> Result<[u32; 2], RasterError> {
        let Some(raster) = self.cpu.as_mut() else {
            return Err(RasterError::Canvas);
        };
        raster.set_device_pixel_ratio(dpr)?;
        self.sync_cpu_buffer()
    }

    /// Resize the bound CPU raster and replace the frame buffer when the
    /// device extent changes.
    ///
    /// # Errors
    ///
    /// [`RasterError::Canvas`] when no raster is bound or the size is refused.
    /// [`RasterError::Extent`] when the new buffer does not fit.
    pub fn resize_cpu(
        &mut self,
        css_width: f64,
        css_height: f64,
        dpr: f64,
    ) -> Result<[u32; 2], RasterError> {
        let Some(raster) = self.cpu.as_mut() else {
            return Err(RasterError::Canvas);
        };
        raster.resize(css_width, css_height, dpr)?;
        self.sync_cpu_buffer()
    }

    /// Keep refining set so a later draw writes the current frame again.
    ///
    /// # Errors
    ///
    /// [`RasterError::Canvas`] when no raster is bound.
    pub fn defer_cpu_presentation(&mut self) -> Result<(), RasterError> {
        let Some(raster) = self.cpu.as_mut() else {
            return Err(RasterError::Canvas);
        };
        raster.defer_presentation();
        self.viewport.set_refining(true);
        Ok(())
    }

    /// Record the current generation as presented.
    ///
    /// # Errors
    ///
    /// [`RasterError::Canvas`] when no raster is bound.
    pub fn accept_cpu_presentation(&mut self) -> Result<(), RasterError> {
        let Some(raster) = self.cpu.as_mut() else {
            return Err(RasterError::Canvas);
        };
        raster.accept_presentation();
        let generation = raster.generation();
        self.viewport.set_refining(false);
        self.viewport.set_generation(generation);
        Ok(())
    }

    fn cpu_generation(&self) -> Result<u32, RasterError> {
        self.cpu
            .as_ref()
            .map(CpuRaster::generation)
            .ok_or(RasterError::Canvas)
    }

    /// The CPU raster's allocation counter, the reservation tests' observation
    /// point. Reading it calls nothing and moves nothing.
    #[must_use]
    pub fn cpu_allocations(&self) -> u32 {
        self.cpu.as_ref().map(CpuRaster::allocations).unwrap_or(0)
    }

    fn draw_requested(&mut self, shade: CpuShade) -> Result<RasterResult, RasterError> {
        let target = self.cpu_device()?;
        let generation = self.cpu_generation()?;
        self.draw_committed_target(shade, RasterQuality::Settled { generation }, target)
    }

    fn accept_committed_layout(&self) -> Result<(), RasterError> {
        let meta = self.last_meta.ok_or(RasterError::Canvas)?;
        let source = [meta.columns, meta.rows];
        match self.shade {
            // The count is the whole check for every shade, so a compact
            // frame is accepted without materializing its plane, and the
            // draw that follows materializes it once through the spare.
            CpuShade::Mono => CpuRaster::accept_mono_count(self.displayed_sample_count(), source),
            CpuShade::Rgb | CpuShade::Converted => {
                CpuRaster::accept_rgb_count(self.displayed_sample_count(), source)
            }
        }
    }

    fn draw_committed_target(
        &mut self,
        shade: CpuShade,
        quality: RasterQuality,
        target: [u32; 2],
    ) -> Result<RasterResult, RasterError> {
        let Some(meta) = self.last_meta else {
            return Err(RasterError::Canvas);
        };
        let source = [meta.columns, meta.rows];
        match shade {
            CpuShade::Mono => self.draw_displayed_mono(source, target, quality),
            CpuShade::Rgb => self.draw_displayed_rgb(source, target, quality),
            CpuShade::Converted => self.draw_displayed_converted(source, target, quality),
        }
    }

    /// Draw the displayed frame through the monochrome route.
    ///
    /// A resident show left the samples in the cache's shared handle, so
    /// this reads that handle: a compact frame converts each `u16` with
    /// `f32::from` as the restore does, exactly the same value, and a full
    /// frame reads the handle's own plane. A commit left them in
    /// `stored_samples`, which this takes and puts back, the buffer reuse
    /// the draw always had.
    fn draw_displayed_mono(
        &mut self,
        source: [u32; 2],
        target: [u32; 2],
        quality: RasterQuality,
    ) -> Result<RasterResult, RasterError> {
        match self.displayed.clone() {
            Some(CompactSamples::U16(words)) => {
                self.draw_cpu_mono_source(MonoSource::Compact(&words), source, target, quality)
            }
            Some(CompactSamples::Full(samples)) => {
                self.draw_cpu_mono_source(MonoSource::Stored(&samples), source, target, quality)
            }
            None => {
                let stored = self.take_stored_samples();
                let drawn =
                    self.draw_cpu_mono_source(MonoSource::Stored(&stored), source, target, quality);
                self.restore_stored_samples(stored);
                drawn
            }
        }
    }

    /// Draw the displayed frame through the interleaved RGB route.
    ///
    /// The colour resolution reads `Stored` samples. A full-precision
    /// resident frame answers from the cache handle without a copy, and a
    /// compact one is materialized once into `stored_samples` and reused by
    /// every later draw, as a commit's own plane is.
    fn draw_displayed_rgb(
        &mut self,
        source: [u32; 2],
        target: [u32; 2],
        quality: RasterQuality,
    ) -> Result<RasterResult, RasterError> {
        if let Some(CompactSamples::Full(samples)) = self.displayed.clone() {
            return self.draw_cpu_rgb(&samples, source, target, quality);
        }
        let stored = self.take_stored_samples();
        let drawn = self.draw_cpu_rgb(&stored, source, target, quality);
        self.restore_stored_samples(stored);
        drawn
    }

    /// Draw the displayed frame through the converted video route, with the
    /// same source the RGB route takes.
    fn draw_displayed_converted(
        &mut self,
        source: [u32; 2],
        target: [u32; 2],
        quality: RasterQuality,
    ) -> Result<RasterResult, RasterError> {
        if let Some(CompactSamples::Full(samples)) = self.displayed.clone() {
            return self.draw_cpu_converted(&samples, source, target, quality);
        }
        let stored = self.take_stored_samples();
        let drawn = self.draw_cpu_converted(&stored, source, target, quality);
        self.restore_stored_samples(stored);
        drawn
    }

    /// Take the displayed samples as `Stored`, materializing a compact
    /// frame's plane when the caller's route needs one.
    ///
    /// The buffer is the once-cell's own plane when it holds one, otherwise
    /// the spare buffer a show or a source clear moved aside, so a restored
    /// plane reuses that capacity and allocates only when it is too small.
    fn take_stored_samples(&mut self) -> Vec<Stored> {
        let mut stored = take_plane(&mut self.stored_samples, &mut self.spare_plane);
        if stored.is_empty()
            && let Some(displayed) = self.displayed.as_ref()
        {
            displayed.restore_into(&mut stored);
        }
        stored
    }

    /// Put a taken plane back, the draw's buffer reuse.
    fn restore_stored_samples(&mut self, stored: Vec<Stored>) {
        let _ = self.stored_samples.set(stored);
    }

    /// Exchange buffers on a successful full-size draw. For a smaller draw, zero bytes past the
    /// drawn prefix and replicate that prefix onto the device-sized presentation
    /// buffer using integer cell coverage.
    fn record_presentation(&mut self, drawn: [u32; 2]) -> Result<(), RasterError> {
        let device = self.cpu_device()?;
        let prefix = rgba_len(drawn)?;
        let full = rgba_len(device)?;
        if self.cpu_rgba.len() != full || self.cpu_present.len() != full || prefix > full {
            return Err(RasterError::OutputLength);
        }
        if drawn == device {
            core::mem::swap(&mut self.cpu_present, &mut self.cpu_rgba);
            self.cpu_reduced = false;
            return Ok(());
        }
        if let Some(tail) = self.cpu_rgba.get_mut(prefix..) {
            tail.fill(0);
        }
        replicate_cells(drawn, device, &self.cpu_rgba, &mut self.cpu_present)?;
        self.cpu_reduced = true;
        Ok(())
    }

    fn sync_cpu_buffer(&mut self) -> Result<[u32; 2], RasterError> {
        let Some(raster) = self.cpu.as_ref() else {
            return Err(RasterError::Canvas);
        };
        let device = raster.device();
        let bytes = rgba_len(device)?;
        if self.cpu_rgba.len() != bytes {
            self.cpu_rgba = vec![0_u8; bytes];
        }
        if self.cpu_present.len() != bytes {
            self.cpu_present = vec![0_u8; bytes];
        }
        let refining = raster.refining();
        let generation = raster.generation();
        self.viewport.set_refining(refining);
        self.viewport.set_generation(generation);
        Ok(device)
    }

    /// Record a presented frame. The payload is generation, drawn width,
    /// drawn height and the viewport flags. The drawn extent is the reduced
    /// grid during interaction and the full device on settle. This does not
    /// read pixels back.
    pub fn present(&mut self, drawn_width: u32, drawn_height: u32) -> u64 {
        self.ring.push_presented(
            u32::from(self.viewport.id()),
            self.viewport.generation(),
            drawn_width,
            drawn_height,
            self.viewport.flags(),
        )
    }

    #[cfg(target_arch = "wasm32")]
    fn address_for(&self, bytes: &[u8]) -> u32 {
        let addr = match bytes.first() {
            Some(byte) => core::ptr::from_ref(byte).addr(),
            None => core::ptr::from_ref(empty_bulk()).addr(),
        };
        u32::try_from(addr).unwrap_or(0)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn address_for(&mut self, bytes: &[u8]) -> u32 {
        let _ = bytes;
        let address = self.next_address;
        self.next_address = next_nonzero(self.next_address);
        address
    }
}

/// `max(1, device / 2)` on each axis. An empty axis is refused.
fn reduced_extent(device: [u32; 2]) -> Result<[u32; 2], RasterError> {
    if device[0] == 0 || device[1] == 0 {
        return Err(RasterError::Extent);
    }
    Ok([(device[0] / 2).max(1), (device[1] / 2).max(1)])
}

pub(crate) fn rgba_len(extent: [u32; 2]) -> Result<usize, RasterError> {
    let width = usize::try_from(extent[0]).map_err(|_| RasterError::Extent)?;
    let height = usize::try_from(extent[1]).map_err(|_| RasterError::Extent)?;
    width
        .checked_mul(height)
        .and_then(|pixels| pixels.checked_mul(4))
        .ok_or(RasterError::Extent)
}

fn rgba_index(x: u32, y: u32, columns: u32) -> Result<usize, RasterError> {
    let column = usize::try_from(x).map_err(|_| RasterError::Extent)?;
    let row = usize::try_from(y).map_err(|_| RasterError::Extent)?;
    let width = usize::try_from(columns).map_err(|_| RasterError::Extent)?;
    row.checked_mul(width)
        .and_then(|offset| offset.checked_add(column))
        .and_then(|index| index.checked_mul(4))
        .ok_or(RasterError::Extent)
}

fn cell_index(
    device_index: u32,
    device_extent: u32,
    drawn_extent: u32,
) -> Result<u32, RasterError> {
    if device_extent == 0 || drawn_extent == 0 {
        return Err(RasterError::Extent);
    }
    // The product is wider than a device index. A saturating `u32` multiply
    // folds the last cells of a wide presentation onto the previous cell.
    let product = u64::from(device_index)
        .checked_mul(u64::from(drawn_extent))
        .ok_or(RasterError::Extent)?;
    let mapped = product / u64::from(device_extent);
    let limit = u64::from(drawn_extent.saturating_sub(1));
    u32::try_from(mapped.min(limit)).map_err(|_| RasterError::Extent)
}

fn replicate_cells(
    drawn: [u32; 2],
    device: [u32; 2],
    source: &[u8],
    destination: &mut [u8],
) -> Result<(), RasterError> {
    let mut y = 0_u32;
    while y < device[1] {
        let source_y = cell_index(y, device[1], drawn[1])?;
        let mut x = 0_u32;
        while x < device[0] {
            let source_x = cell_index(x, device[0], drawn[0])?;
            let from = rgba_index(source_x, source_y, drawn[0])?;
            let to = rgba_index(x, y, device[0])?;
            let Some(src) = source.get(from..).and_then(|tail| tail.get(..4)) else {
                return Err(RasterError::OutputLength);
            };
            let Some(dst) = destination.get_mut(to..).and_then(|tail| tail.get_mut(..4)) else {
                return Err(RasterError::OutputLength);
            };
            dst.copy_from_slice(src);
            x = x.saturating_add(1);
        }
        y = y.saturating_add(1);
    }
    Ok(())
}

fn next_nonzero(current: u32) -> u32 {
    let next = current.wrapping_add(1);
    if next == 0 { 1 } else { next }
}

/// Fill `last_frame` with the little-endian wire bytes of `displayed`.
///
/// On a little-endian host `last_frame` returns the stored plane's own byte
/// view, so this is only reached there when the plane cannot be viewed, which
/// it never is, and the function is the big-endian mirror's only writer, on a
/// resident show and on a u16 commit. No supported target is big-endian today, and the path stays
/// so the code is correct if one is added. It is a free function rather than a
/// method so a resident show can call it while the cache lookup still borrows
/// `frames`.
fn mirror_wire_bytes(last_frame: &mut Vec<u8>, displayed: Option<&CompactSamples>) {
    last_frame.clear();
    let Some(displayed) = displayed else {
        return;
    };
    match displayed {
        CompactSamples::Full(samples) => {
            last_frame.reserve(samples.len() * 4);
            for stored in samples.iter() {
                last_frame.extend_from_slice(&stored.0.to_le_bytes());
            }
        }
        CompactSamples::U16(words) => {
            last_frame.reserve(words.len() * 4);
            for word in words.iter() {
                last_frame.extend_from_slice(&f32::from(*word).to_le_bytes());
            }
        }
    }
}

/// Take the plane buffer a materialization may reuse: the once-cell's own
/// plane when it holds one, otherwise the spare buffer, which keeps its
/// capacity across a show or a source clear.
///
/// A free function rather than a method for `mirror_wire_bytes`' reason: a
/// resident show moves the plane while the cache lookup still borrows
/// `frames`, so only the two fields may be borrowed.
fn take_plane(stored_samples: &mut OnceCell<Vec<Stored>>, spare: &mut Vec<Stored>) -> Vec<Stored> {
    stored_samples
        .take()
        .unwrap_or_else(|| core::mem::take(spare))
}

/// Move the materialized plane into the spare buffer, keeping the larger
/// capacity for the next materialization instead of dropping it.
///
/// A free function for the same reason as [`take_plane`].
fn stash_plane(stored_samples: &mut OnceCell<Vec<Stored>>, spare: &mut Vec<Stored>) {
    let Some(mut plane) = stored_samples.take() else {
        return;
    };
    plane.clear();
    if plane.capacity() > spare.capacity() {
        *spare = plane;
    }
}

#[cfg(target_arch = "wasm32")]
fn empty_bulk() -> &'static u8 {
    static EMPTY_BULK: u8 = 0;
    &EMPTY_BULK
}

/// The one lazy initializer of the actual export path, the F-241 repair of
/// 2026-11-17.
///
/// `bind::with_session` calls exactly this function when its slot is empty,
/// and the host tests call the same body, so the tested selection is the
/// factory's own choice. The existing `video-worker` feature is the
/// dedicated video module's policy: with it, the explicit video owner is
/// chosen once through [`Session::open_video`] before any allocation or
/// command, and a video-constructor refusal yields no session, so there is
/// no generic fallback. Without it, including the shipping render and
/// decode modules and every generic build, the identity owner and its
/// failure behaviour stay exactly as they were.
///
/// Not compiled on a non-test host build, where `bind` does not exist and
/// no export path can call it.
#[cfg(any(test, target_arch = "wasm32"))]
fn new_bind_session() -> Option<Session> {
    if cfg!(feature = "video-worker") {
        Session::open_video(1).ok()
    } else {
        let Ok(viewport) = StackViewport::try_identity(1) else {
            return None;
        };
        Some(Session::new(viewport))
    }
}

/// F-300. Rebuild a VOI LUT item from the decode module's wire through
/// `LutDescriptor::new`, which validates it, PS3.3 C.11.2.1.1: the declared
/// count, where 0 means 65,536, must equal `n`, bits per entry must be 8 or
/// 16, the first mapped value must fit the descriptor's US or SS second
/// value, and every entry must be a finite integer inside the declared
/// bits. The wire's length must be exactly `16 + 4n`. No integer cast.
fn voi_lut_from_wire(wire: &[u8]) -> Result<LutDescriptor, SessionError> {
    let word = |at: usize| -> Result<[u8; 4], SessionError> {
        wire.get(at..at + 4)
            .and_then(|bytes| <[u8; 4]>::try_from(bytes).ok())
            .ok_or(SessionError::VoiLut)
    };
    let declared = u16::try_from(u32::from_le_bytes(word(0)?)).map_err(|_| SessionError::VoiLut)?;
    let first = i32::from_le_bytes(word(4)?);
    let bits = u8::try_from(u32::from_le_bytes(word(8)?)).map_err(|_| SessionError::VoiLut)?;
    let count = usize::try_from(u32::from_le_bytes(word(12)?)).map_err(|_| SessionError::VoiLut)?;
    let entries = wire.get(16..).ok_or(SessionError::VoiLut)?;
    if Some(entries.len()) != count.checked_mul(4) {
        return Err(SessionError::VoiLut);
    }
    let values = entries
        .chunks_exact(4)
        .map(|bytes| {
            <[u8; 4]>::try_from(bytes)
                .map(f32::from_le_bytes)
                .map_err(|_| SessionError::VoiLut)
        })
        .collect::<Result<Vec<f32>, SessionError>>()?;
    LutDescriptor::new(declared, first, bits, values).map_err(|_| SessionError::VoiLut)
}

/// The presentation mask accept's wasm ABI answer table, F-247. The bind
/// export `accept_presentation_mask` maps the session's refusal to the
/// code the page's render worker names: 1 accepted, 0 stale or no
/// session, 2 a refused mask wire form (`mask`), 3 a wire length that is
/// not the outstanding buffer's (`wrong-length`). Native tests call this
/// table directly, the same pattern as `new_bind_session`, because the
/// bind module compiles on wasm32 only.
#[cfg(any(test, all(target_arch = "wasm32", not(feature = "video-worker"))))]
#[must_use]
fn accept_answer(error: SessionError) -> u32 {
    match error {
        SessionError::Mask | SessionError::VoiLut => 2,
        SessionError::Length => 3,
        _ => 0,
    }
}

/// Wasm exports. Native tests call [`Session`] directly.
#[cfg(target_arch = "wasm32")]
pub(crate) mod bind {
    use std::cell::RefCell;

    use ocelli_viewport::boundary::{EVENT_HEADER_BYTES, EVENT_STRIDE};
    use ocelli_viewport::commands::STATE_BYTES;
    use ocelli_viewport::ring::RING_CAPACITY;
    use wasm_bindgen::prelude::wasm_bindgen;

    use super::{FrameMeta, Session, SessionError};

    thread_local! {
        static SESSION: RefCell<Option<Session>> = const { RefCell::new(None) };
    }

    pub(crate) fn with_session<T>(body: impl FnOnce(&mut Session) -> T) -> Option<T> {
        SESSION.with(|slot| {
            let Ok(mut session) = slot.try_borrow_mut() else {
                return None;
            };
            if session.is_none() {
                *session = super::new_bind_session();
            }
            session.as_mut().map(body)
        })
    }

    #[wasm_bindgen(js_name = alloc)]
    pub fn alloc(len: u32) -> u32 {
        with_session(|session| session.alloc(len)).unwrap_or(0)
    }

    #[wasm_bindgen(js_name = bulk_ticket)]
    pub fn bulk_ticket() -> u32 {
        with_session(|session| session.bulk_ticket()).unwrap_or(0)
    }

    #[wasm_bindgen(js_name = apply_commands)]
    pub fn apply_commands(ticket: u32, len: u32) -> u32 {
        with_session(|session| session.apply_commands(ticket, len)).unwrap_or(0)
    }

    /// Private flat ABI keeps ownership and row/column units explicit.
    #[expect(
        clippy::too_many_arguments,
        reason = "the private wasm ABI passes the five selected payload identity fields and two spacing steps explicitly beside bulk ticket/length"
    )]
    #[wasm_bindgen(js_name = apply_frame_commands_with_aspect)]
    pub fn apply_frame_commands_with_aspect(
        ticket: u32,
        len: u32,
        index: u32,
        epoch: u32,
        content: u64,
        columns: u32,
        rows: u32,
        row_step: f64,
        column_step: f64,
    ) -> u32 {
        with_session(|session| {
            session.apply_frame_commands_with_aspect(
                ticket,
                len,
                super::FramePayloadIdentity {
                    index,
                    epoch,
                    content,
                    columns,
                    rows,
                },
                row_step,
                column_step,
            )
        })
        .unwrap_or(0)
    }

    #[wasm_bindgen(js_name = commit_frame)]
    pub fn commit_frame(
        ticket: u32,
        len: u32,
        viewport: u32,
        columns: u32,
        rows: u32,
        generation: u32,
    ) -> u32 {
        let meta = FrameMeta {
            viewport,
            columns,
            rows,
            generation,
        };
        match with_session(|session| session.commit_frame(ticket, len, meta)) {
            Some(Ok(())) => 1,
            _ => 0,
        }
    }

    /// Drop the current bulk slot. A foreign ticket returns 0 and leaves it.
    #[wasm_bindgen(js_name = release_bulk)]
    pub fn release_bulk(ticket: u32) -> u32 {
        let released = with_session(|session| session.release_bulk(ticket)).unwrap_or(false);
        u32::from(released)
    }

    #[wasm_bindgen(js_name = copy_state)]
    pub fn copy_state() -> Vec<u8> {
        let mut out = vec![0_u8; STATE_BYTES];
        let copied = with_session(|session| session.copy_state(&mut out)).unwrap_or(0);
        if usize::try_from(copied).unwrap_or(0) == STATE_BYTES {
            out
        } else {
            Vec::new()
        }
    }

    #[wasm_bindgen(js_name = configure_stack)]
    pub fn configure_stack(ticket: u32, len: u32) -> u32 {
        with_session(|session| session.configure_stack(ticket, len).unwrap_or(0)).unwrap_or(0)
    }

    #[wasm_bindgen(js_name = commit_selected_frame)]
    pub fn commit_selected_frame(
        ticket: u32,
        len: u32,
        viewport: u32,
        columns: u32,
        rows: u32,
        index: u32,
        epoch: u32,
    ) -> u32 {
        with_session(|session| {
            let meta = FrameMeta {
                viewport,
                columns,
                rows,
                generation: 0,
            };
            u32::from(
                session
                    .commit_selected_frame(ticket, len, meta, index, epoch)
                    .is_ok(),
            )
        })
        .unwrap_or(0)
    }

    /// Move the frame cache's budget. Evictions and the budget change leave
    /// through the ring.
    #[wasm_bindgen(js_name = set_frame_budget)]
    pub fn set_frame_budget(bytes: u32) -> u32 {
        with_session(|session| session.set_frame_budget(bytes)).unwrap_or(0)
    }

    /// Commit the selected frame and cache it under `content`. 1 committed,
    /// 0 refused as `commit_selected_frame` refuses.
    #[expect(
        clippy::too_many_arguments,
        reason = "a wasm-bindgen export takes the frame's metadata as flat numbers, as \
                  commit_selected_frame does, and the content id is the eighth"
    )]
    #[wasm_bindgen(js_name = commit_cached_frame)]
    pub fn commit_cached_frame(
        ticket: u32,
        len: u32,
        viewport: u32,
        columns: u32,
        rows: u32,
        index: u32,
        epoch: u32,
        content: u64,
    ) -> u32 {
        with_session(|session| {
            let meta = FrameMeta {
                viewport,
                columns,
                rows,
                generation: 0,
            };
            u32::from(
                session
                    .commit_cached_frame(ticket, len, meta, index, epoch, content)
                    .is_ok(),
            )
        })
        .unwrap_or(0)
    }

    /// F-325. Commit the selected frame from a u16 wire and cache it under
    /// `content`. 1 committed, 0 refused as `commit_cached_frame_u16`
    /// refuses, including a wire that is not one or three words per pixel.
    #[expect(
        clippy::too_many_arguments,
        reason = "a wasm-bindgen export takes the frame's metadata as flat numbers, as \
                  commit_cached_frame does, and the content id is the eighth"
    )]
    #[wasm_bindgen(js_name = commit_cached_frame_u16)]
    pub fn commit_cached_frame_u16(
        ticket: u32,
        len: u32,
        viewport: u32,
        columns: u32,
        rows: u32,
        index: u32,
        epoch: u32,
        content: u64,
    ) -> u32 {
        with_session(|session| {
            let meta = FrameMeta {
                viewport,
                columns,
                rows,
                generation: 0,
            };
            u32::from(
                session
                    .commit_cached_frame_u16(ticket, len, meta, index, epoch, content)
                    .is_ok(),
            )
        })
        .unwrap_or(0)
    }

    /// F-301. 1 lets the explicit invert reach colour frames, the stack
    /// view's setting, and 0 draws colour as stored, the default. Any other
    /// value is refused with 0 and changes nothing. Returns 1 when set.
    #[wasm_bindgen(js_name = set_colour_invert)]
    pub fn set_colour_invert(enabled: u32) -> u32 {
        if enabled > 1 {
            return 0;
        }
        with_session(|session| {
            session.set_colour_invert(enabled == 1);
            1
        })
        .unwrap_or(0)
    }

    /// Cache one frame of the current epoch without displaying it, F-301's
    /// prefetch. 1 accepted, which the cache keeps unless its budget is
    /// zero or its own admission refuses, and 0 refused as
    /// `Session::cache_frame` refuses.
    #[expect(
        clippy::too_many_arguments,
        reason = "a wasm-bindgen export takes the frame's metadata as flat numbers, as \
                  commit_cached_frame does"
    )]
    #[wasm_bindgen(js_name = cache_frame)]
    pub fn cache_frame(
        ticket: u32,
        len: u32,
        viewport: u32,
        columns: u32,
        rows: u32,
        index: u32,
        epoch: u32,
        content: u64,
    ) -> u32 {
        with_session(|session| {
            let meta = FrameMeta {
                viewport,
                columns,
                rows,
                generation: 0,
            };
            u32::from(
                session
                    .cache_frame(ticket, len, meta, index, epoch, content)
                    .is_ok(),
            )
        })
        .unwrap_or(0)
    }

    /// F-325. Cache one frame of the current epoch from a u16 wire without
    /// displaying it. 1 accepted as `cache_frame_u16` accepts, 0 refused.
    #[expect(
        clippy::too_many_arguments,
        reason = "a wasm-bindgen export takes the frame's metadata as flat numbers, as \
                  cache_frame does"
    )]
    #[wasm_bindgen(js_name = cache_frame_u16)]
    pub fn cache_frame_u16(
        ticket: u32,
        len: u32,
        viewport: u32,
        columns: u32,
        rows: u32,
        index: u32,
        epoch: u32,
        content: u64,
    ) -> u32 {
        with_session(|session| {
            let meta = FrameMeta {
                viewport,
                columns,
                rows,
                generation: 0,
            };
            u32::from(
                session
                    .cache_frame_u16(ticket, len, meta, index, epoch, content)
                    .is_ok(),
            )
        })
        .unwrap_or(0)
    }

    /// 1 when the stack key at `index` answers for the identity and extent.
    /// A query is not a use.
    #[wasm_bindgen(js_name = frame_resident)]
    pub fn frame_resident(index: u32, epoch: u32, content: u64, columns: u32, rows: u32) -> u32 {
        u32::from(
            with_session(|session| session.frame_resident(index, epoch, content, columns, rows))
                .unwrap_or(false),
        )
    }

    /// 1 shown, 0 on a miss, a stale entry or a wrong epoch, and 2 when the
    /// index is not the selected one, which `showResident` answers with the
    /// coded `CommitRefused`.
    #[wasm_bindgen(js_name = show_resident)]
    pub fn show_resident(index: u32, epoch: u32, content: u64, columns: u32, rows: u32) -> u32 {
        with_session(
            |session| match session.show_resident(index, epoch, content, columns, rows) {
                Ok(shown) => shown,
                Err(SessionError::Selection) => 2,
                Err(_) => 0,
            },
        )
        .unwrap_or(0)
    }

    /// F-247. 1 accepted or applied, 0 refused as stale or foreign, 2
    /// when the mask's wire form is refused, and 3 when the length is not
    /// the outstanding buffer's, each outcome its own code (review pass 2,
    /// N4). Every refusal leaves the just-committed frame unmasked. The
    /// caller releases its slot ticket on any return below 1, so a refusal
    /// never strands the outstanding allocation.
    ///
    /// The lead ruling after the remote half's review pass 1 keeps this
    /// export out of the video build: no video worker reaches it, and this
    /// plan says video frames carry no shutter or overlay mask. The lint
    /// fires only on the host build, where the wasm-bindgen expansion keeps
    /// the six parameters, so the expectation is scoped to it.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        expect(
            clippy::too_many_arguments,
            reason = "a wasm-bindgen export takes the frame's identity as flat numbers, \
                      as commit_cached_frame does"
        )
    )]
    #[cfg(not(feature = "video-worker"))]
    #[wasm_bindgen(js_name = accept_presentation_mask)]
    pub fn accept_presentation_mask(
        ticket: u32,
        len: u32,
        enable: bool,
        index: u32,
        epoch: u32,
        content: u64,
    ) -> u32 {
        with_session(|session| {
            session
                .accept_presentation_mask(ticket, len, enable, index, epoch, content)
                .unwrap_or_else(super::accept_answer)
        })
        .unwrap_or(0)
    }

    /// F-300. 1 installed, dropped or unchanged, 0 refused as stale or
    /// foreign, 2 when the VOI LUT wire is refused (`voi-lut`), and 3 when
    /// the length is not the outstanding buffer's. Every refusal consumes
    /// the caller's slot and leaves stage 2 as it was. `enable` 0 drops an
    /// installed item and restores the window under it. Kept out of the
    /// video build, as `accept_presentation_mask` is.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        expect(
            clippy::too_many_arguments,
            reason = "a wasm-bindgen export takes the frame's identity as flat numbers, \
                      as accept_presentation_mask does"
        )
    )]
    #[cfg(not(feature = "video-worker"))]
    #[wasm_bindgen(js_name = accept_voi_lut)]
    pub fn accept_voi_lut(
        ticket: u32,
        len: u32,
        enable: u32,
        index: u32,
        epoch: u32,
        content: u64,
    ) -> u32 {
        with_session(|session| {
            session
                .accept_voi_lut(ticket, len, enable != 0, index, epoch, content)
                .unwrap_or_else(super::accept_answer)
        })
        .unwrap_or(0)
    }

    /// Release every cached frame of `series`. Returns the frame count.
    #[wasm_bindgen(js_name = release_series)]
    pub fn release_series(series: u64) -> u32 {
        with_session(|session| session.release_series(series)).unwrap_or(0)
    }

    /// Release one cached frame. 1 when it was held, 0 when it was not.
    #[wasm_bindgen(js_name = release_frame)]
    pub fn release_frame(series: u64, instance: u32, frame: u32) -> u32 {
        with_session(|session| session.release_frame(series, instance, frame)).unwrap_or(0)
    }

    #[wasm_bindgen(js_name = request_frame_pressure)]
    pub fn request_frame_pressure() -> u32 {
        with_session(|session| session.request_frame_pressure()).unwrap_or(0)
    }

    /// The content id of the outstanding slot's bytes, or `undefined` on a
    /// refusal. `0` is a legitimate id, so `undefined` is the refusal.
    #[wasm_bindgen(js_name = content_id)]
    pub fn content_id(ticket: u32, len: u32, uid_len: u32, ts_len: u32) -> Option<u64> {
        with_session(|session| session.content_id(ticket, len, uid_len, ts_len)).unwrap_or(None)
    }

    /// Header plus pending events, already copied out of the ring.
    /// There is no `ring_ptr`. A pointer would be a view over linear memory.
    #[wasm_bindgen(js_name = drain_events)]
    pub fn drain_events() -> Vec<u8> {
        let capacity = usize::try_from(RING_CAPACITY).unwrap_or(0);
        let mut out =
            vec![0_u8; EVENT_HEADER_BYTES.saturating_add(capacity.saturating_mul(EVENT_STRIDE))];
        let copied = with_session(|session| session.copy_ring(&mut out)).unwrap_or(0);
        out.truncate(copied);
        out
    }

    #[wasm_bindgen(js_name = ring_capacity)]
    pub fn ring_capacity() -> u32 {
        RING_CAPACITY
    }

    /// Copied JSON. Empty when the session is missing or the record is refused.
    #[wasm_bindgen(js_name = snapshot)]
    pub fn snapshot() -> Vec<u8> {
        with_session(super::Session::snapshot).unwrap_or_default()
    }

    /// Code from the last [`snapshot`]. Zero after a success and when no
    /// session could be opened.
    #[wasm_bindgen(js_name = snapshot_error)]
    pub fn snapshot_error() -> u32 {
        with_session(|session| session.snapshot_error()).unwrap_or(0)
    }

    /// Zero on success. A missing session is
    /// [`ocelli_viewport::snapshot::SNAPSHOT_ERROR_CHAIN_UNAVAILABLE`],
    /// which is not success.
    #[wasm_bindgen(js_name = restore_snapshot)]
    pub fn restore_snapshot(bytes: &[u8]) -> u32 {
        with_session(|session| session.restore_snapshot(bytes))
            .unwrap_or(ocelli_viewport::snapshot::SNAPSHOT_ERROR_CHAIN_UNAVAILABLE)
    }
}

#[cfg(test)]
mod tests {
    use ocelli_cache::{FrameKey, SeriesId};
    use ocelli_core::Stored;
    use ocelli_pixel::{
        LutChain, LutDescriptor, ModalityTransform, PhotometricInterpretation,
        PresentationLutEvidence, VoiFunction, VoiTransform, lut_descriptor_clones,
    };
    use ocelli_render::{RasterError, RasterQuality};
    use ocelli_viewport::commands::{STATE_BYTES, StackViewport};
    use ocelli_viewport::presentation::{Colormap, Presentation};
    use ocelli_viewport::ring::KIND_PRESENTED;
    use ocelli_viewport::scroll::StackSequence;

    use super::{FrameMeta, FramePayloadIdentity, Session, SessionError};

    fn require_viewport(id: u16) -> StackViewport {
        let built = StackViewport::try_identity(id);
        assert!(built.is_ok());
        match built {
            Ok(value) => value,
            Err(_) => unreachable!("identity chain is in domain"),
        }
    }

    fn fit_bytes(id: u16) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&1_u16.to_le_bytes());
        out.extend_from_slice(&id.to_le_bytes());
        out.extend_from_slice(&24_u32.to_le_bytes());
        out.extend_from_slice(&8.0_f64.to_le_bytes());
        out.extend_from_slice(&8.0_f64.to_le_bytes());
        out.extend_from_slice(&2_u32.to_le_bytes());
        out.extend_from_slice(&4_u32.to_le_bytes());
        out
    }

    fn fill(session: &mut Session, address: u32, bytes: &[u8]) {
        let Some(slot) = session.bulk_mut(address) else {
            unreachable!("address was just allocated");
        };
        assert_eq!(slot.len(), bytes.len());
        slot.copy_from_slice(bytes);
    }

    fn slot(session: &mut Session, len: u32) -> (u32, u32) {
        let address = session.alloc(len);
        (address, session.bulk_ticket())
    }

    /// Install a stack of one 16-byte key per index, the video open's own
    /// composition, and return the new epoch.
    fn configure_video_stack(session: &mut Session, count: u32) -> u32 {
        let len = count * 16;
        let (address, ticket) = slot(session, len);
        let Some(buffer) = session.bulk_mut(address) else {
            unreachable!("address was just allocated");
        };
        for (index, key) in buffer.chunks_exact_mut(16).enumerate() {
            if let Some(frame) = key.get_mut(12..16) {
                frame.copy_from_slice(&u32::try_from(index).unwrap_or(0).to_le_bytes());
            }
        }
        match session.configure_stack(ticket, len) {
            Ok(epoch) => epoch,
            Err(_) => unreachable!("the test's own keys fit the bulk slot"),
        }
    }

    #[test]
    fn last_frame_recovers_exact_wire_bytes() {
        let mut session = Session::new(require_viewport(7));

        // Empty: no samples, empty mirror, empty view.
        session.remember_frame(&[]);
        assert!(session.stored_samples().is_empty());
        assert!(session.last_frame().is_empty());

        // Aligned raw values: signed zero, signalling NaN payload, infinities.
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&(-0.0f32).to_le_bytes());
        bytes.extend_from_slice(&f32::from_bits(0x7f80_0001).to_le_bytes());
        bytes.extend_from_slice(&f32::INFINITY.to_le_bytes());
        bytes.extend_from_slice(&f32::NEG_INFINITY.to_le_bytes());
        session.remember_frame(&bytes);
        assert_eq!(session.stored_samples().len(), 4);
        assert_eq!(session.last_frame(), bytes.as_slice());

        #[cfg(target_endian = "little")]
        {
            assert_eq!(
                session.last_frame().as_ptr(),
                session.stored_samples().as_ptr().cast::<u8>()
            );
        }

        // Non-multiple tail: stored samples cleared, raw mirror retained.
        let tail = [0x01u8, 0x02, 0x03];
        session.remember_frame(&tail);
        assert!(session.stored_samples().is_empty());
        assert_eq!(session.last_frame(), tail.as_slice());

        // Back to aligned: mirror must not be stale from the tail.
        let aligned = 0x3f80_0000u32.to_le_bytes();
        session.remember_frame(&aligned);
        assert_eq!(session.stored_samples().len(), 1);
        assert_eq!(session.last_frame(), aligned.as_slice());

        #[cfg(target_endian = "little")]
        {
            assert_eq!(
                session.last_frame().as_ptr(),
                session.stored_samples().as_ptr().cast::<u8>()
            );
        }

        // Self check: aligned nonempty view length matches sample count times four.
        assert_eq!(
            session.last_frame().len(),
            session.stored_samples().len() * 4
        );
    }

    #[test]
    fn alloc_commit_and_a_duplicate_commit_keeps_the_accepted_bytes() {
        let mut session = Session::new(require_viewport(7));
        assert_eq!(session.alloc(67_108_865), 0);
        let (held, ticket) = slot(&mut session, 4);
        assert_ne!(held, 0);
        assert_ne!(ticket, 0);
        assert_ne!(held, ticket);
        assert_eq!(session.alloc(4), 0);
        fill(&mut session, held, &[9, 8, 7, 6]);
        let meta = FrameMeta {
            viewport: 7,
            columns: 1,
            rows: 1,
            generation: 3,
        };
        assert_eq!(session.commit_frame(ticket, 4, meta), Ok(()));
        assert_eq!(session.last_frame(), &[9, 8, 7, 6]);
        assert_eq!(session.last_meta(), Some(meta));
        assert_eq!(session.viewport().generation(), 3);
        assert_eq!(
            session.commit_frame(ticket, 4, meta),
            Err(SessionError::Stale)
        );
        assert_eq!(session.last_frame(), &[9, 8, 7, 6]);
        let (again, again_ticket) = slot(&mut session, 4);
        assert_ne!(again, 0);
        assert_ne!(again, held);
        assert_ne!(again_ticket, ticket);
        assert_eq!(
            session.commit_frame(ticket, 4, meta),
            Err(SessionError::Stale)
        );
        assert_eq!(session.bulk_ticket(), again_ticket);
        assert_eq!(session.commit_frame(again_ticket, 4, meta), Ok(()));
    }

    /// The epoch advance is wrapping addition mapping zero to one, so the
    /// accepted source's epoch is an opaque equality identity: it never
    /// reads as an unbounded counter and never orders by greater than. The
    /// video open's outcome copies whatever the install returned, and this
    /// is the whole law the value obeys.
    #[test]
    fn the_epoch_advance_maps_zero_to_one() {
        assert_eq!(super::next_nonzero(0), 1);
        assert_eq!(super::next_nonzero(1), 2);
        assert_eq!(super::next_nonzero(u32::MAX), 1);
    }

    #[test]
    fn take_bulk_moves_the_slot_once() {
        let mut session = Session::new(require_viewport(3));
        let (held, ticket) = slot(&mut session, 4);
        fill(&mut session, held, &[1, 2, 3, 4]);
        // A foreign ticket and ticket 0 leave the slot, so a second alloc
        // is refused while one is outstanding.
        assert_eq!(session.take_bulk(0), None);
        assert_eq!(session.take_bulk(ticket + 1), None);
        assert_eq!(session.alloc(4), 0);
        // The current ticket takes the bytes and drops the slot, so the
        // video open's stack keys fit in the slot the stream left.
        assert_eq!(session.take_bulk(ticket), Some(vec![1, 2, 3, 4]));
        assert_eq!(session.take_bulk(ticket), None, "the slot is gone");
        let (again, _) = slot(&mut session, 4);
        assert_ne!(again, 0, "the slot is free for the next allocation");
    }

    #[test]
    fn a_mismatched_commit_releases_the_slot_and_keeps_no_bytes() {
        let mut session = Session::new(require_viewport(7));
        let (address, ticket) = slot(&mut session, 4);
        fill(&mut session, address, &[1, 2, 3, 4]);
        let meta = FrameMeta {
            viewport: 7,
            columns: 1,
            rows: 1,
            generation: 1,
        };
        assert_eq!(
            session.commit_frame(ticket, 3, meta),
            Err(SessionError::Length)
        );
        assert!(session.last_frame().is_empty());
        assert_eq!(session.last_meta(), None);
        let foreign = FrameMeta {
            viewport: 9,
            columns: 1,
            rows: 1,
            generation: 1,
        };
        let (next, next_ticket) = slot(&mut session, 4);
        assert_ne!(next, 0);
        fill(&mut session, next, &[1, 2, 3, 4]);
        assert_eq!(
            session.commit_frame(next_ticket, 4, foreign),
            Err(SessionError::Viewport)
        );
        assert!(session.last_frame().is_empty());
        assert_ne!(session.alloc(1), 0);
    }

    #[test]
    fn an_empty_alloc_is_a_nonzero_token_and_zero_is_still_failure() {
        let mut session = Session::new(require_viewport(7));
        let (address, ticket) = slot(&mut session, 0);
        assert_ne!(address, 0);
        assert_ne!(ticket, 0);
        let meta = FrameMeta {
            viewport: 7,
            columns: 0,
            rows: 0,
            generation: 4,
        };
        assert_eq!(session.commit_frame(ticket, 0, meta), Ok(()));
        assert!(session.last_frame().is_empty());
        assert_eq!(session.viewport().generation(), 4);
        assert_eq!(session.commit_frame(0, 0, meta), Err(SessionError::Stale));
    }

    #[test]
    fn apply_commands_uses_the_slot_once_and_a_refusal_returns_zero() {
        let viewport = require_viewport(7);
        let mut session = Session::new(viewport);
        let bytes = fit_bytes(7);
        let (address, ticket) = slot(&mut session, u32::try_from(bytes.len()).unwrap_or(0));
        assert_ne!(address, 0);
        fill(&mut session, address, &bytes);
        assert_eq!(
            session.apply_commands(ticket, u32::try_from(bytes.len()).unwrap_or(0)),
            1
        );
        assert_eq!(session.viewport().columns(), 2);
        assert!(session.bulk_mut(address).is_none());

        let mut refused = fit_bytes(7);
        refused.extend_from_slice(&7_u16.to_le_bytes());
        refused.extend_from_slice(&7_u16.to_le_bytes());
        refused.extend_from_slice(&17_u32.to_le_bytes());
        refused.extend_from_slice(&40.0_f64.to_le_bytes());
        refused.extend_from_slice(&0.0_f64.to_le_bytes());
        refused.push(0);
        let before = session.viewport().columns();
        let (bad, bad_ticket) = slot(&mut session, u32::try_from(refused.len()).unwrap_or(0));
        fill(&mut session, bad, &refused);
        assert_eq!(
            session.apply_commands(0, u32::try_from(refused.len()).unwrap_or(0)),
            0
        );
        assert_eq!(session.bulk_ticket(), bad_ticket);
        assert_eq!(
            session.apply_commands(bad_ticket, u32::try_from(refused.len()).unwrap_or(0)),
            0
        );
        assert_eq!(session.viewport().columns(), before);
        assert_ne!(session.alloc(1), 0);
    }

    #[test]
    fn a_voi_sequence_batch_returns_zero_and_the_fit_does_not_stick() {
        let table = LutDescriptor::new(3, 0, 8, vec![5.0, 15.0, 25.0]);
        assert!(table.is_ok());
        let Ok(table) = table else {
            unreachable!("three-entry descriptor is in domain");
        };
        let modality = ModalityTransform::new(None, Some(1.0), Some(0.0));
        assert!(modality.is_ok());
        let Ok(modality) = modality else {
            unreachable!("slope 1 is in domain");
        };
        let voi = VoiTransform::new(
            Some(table),
            &[40.0],
            &[400.0],
            0,
            VoiFunction::Linear,
            0.0,
            255.0,
        );
        assert!(voi.is_ok());
        let Ok(voi) = voi else {
            unreachable!("sequence window is in domain");
        };
        let chain = LutChain::new(
            modality,
            voi,
            PhotometricInterpretation::Monochrome2,
            PresentationLutEvidence::Absent,
        );
        assert!(chain.is_ok());
        let Ok(chain) = chain else {
            unreachable!("monochrome chain is in domain");
        };
        let presentation = Presentation::new(
            chain,
            PhotometricInterpretation::Monochrome2,
            PresentationLutEvidence::Absent,
            Colormap::Grey,
        );
        let keys = [FrameKey::new(SeriesId(1), 0, 0)];
        let viewport = StackViewport::new(7, presentation, StackSequence::new(&keys));
        let mut session = Session::new(viewport);
        let mut bytes = fit_bytes(7);
        bytes.extend_from_slice(&7_u16.to_le_bytes());
        bytes.extend_from_slice(&7_u16.to_le_bytes());
        bytes.extend_from_slice(&17_u32.to_le_bytes());
        bytes.extend_from_slice(&40.0_f64.to_le_bytes());
        bytes.extend_from_slice(&400.0_f64.to_le_bytes());
        bytes.push(0);
        let (address, ticket) = slot(&mut session, u32::try_from(bytes.len()).unwrap_or(0));
        fill(&mut session, address, &bytes);
        assert_eq!(
            session.apply_commands(ticket, u32::try_from(bytes.len()).unwrap_or(0)),
            0
        );
        assert_eq!(session.viewport().columns(), 0);
    }

    fn read_u32(bytes: &[u8], at: usize) -> u32 {
        let mut buf = [0_u8; 4];
        let Some(slot) = bytes.get(at..at + 4) else {
            return u32::MAX;
        };
        buf.copy_from_slice(slot);
        u32::from_le_bytes(buf)
    }

    #[test]
    fn the_bulk_limit_is_64_mib_inclusive() {
        let mut session = Session::new(require_viewport(1));
        let (address, ticket) = slot(&mut session, 67_108_864);
        assert_ne!(address, 0);
        assert_ne!(ticket, 0);
        assert_eq!(
            session.bulk_mut(address).map(|bytes| bytes.len()),
            Some(67_108_864)
        );
    }

    #[test]
    fn state_and_presented_events_are_copies() {
        let mut session = Session::new(require_viewport(7));
        assert_eq!(session.copy_state(&mut [0_u8; 4]), 0);
        let mut state = [0_u8; 96];
        assert_eq!(session.copy_state(&mut state), 96);
        let (_address, ticket) = slot(&mut session, 0);
        let meta = FrameMeta {
            viewport: 7,
            columns: 0,
            rows: 0,
            generation: 9,
        };
        assert_eq!(session.commit_frame(ticket, 0, meta), Ok(()));
        assert_eq!(session.present(20, 10), 0);
        let mut out = vec![0_u8; 16 + 48];
        assert_eq!(session.copy_ring(&mut out), 16 + 48);
        assert_eq!(read_u32(&out, 0), 1);
        assert_eq!(read_u32(&out, 16), KIND_PRESENTED);
        assert_eq!(read_u32(&out, 32), 9);
        assert_eq!(read_u32(&out, 36), 20);
        assert_eq!(read_u32(&out, 40), 10);
        assert_eq!(session.copy_ring(&mut out), 16);
        assert_eq!(read_u32(&out, 0), 0);
    }

    #[test]
    fn a_foreign_commit_keeps_the_outstanding_bytes() {
        let mut session = Session::new(require_viewport(7));
        let (held, ticket) = slot(&mut session, 4);
        assert_ne!(held, 0);
        fill(&mut session, held, &[4, 3, 2, 1]);
        let meta = FrameMeta {
            viewport: 7,
            columns: 1,
            rows: 1,
            generation: 2,
        };
        assert_eq!(session.commit_frame(0, 4, meta), Err(SessionError::Stale));
        assert_eq!(session.bulk_ticket(), ticket);
        assert_eq!(session.commit_frame(ticket, 4, meta), Ok(()));
        assert_eq!(session.last_frame(), &[4, 3, 2, 1]);
    }

    #[test]
    fn draw_and_idle_do_not_clone_lut_buffers() -> std::io::Result<()> {
        // The counter belongs to the process. Run the measurement alone so
        // another test's legitimate clones cannot enter the reading.
        const CHILD: &str = "OCELLI_LUT_CLONE_TEST_CHILD";
        if std::env::var_os(CHILD).is_none() {
            let executable = std::env::current_exe()?;
            let result = std::process::Command::new(executable)
                .args([
                    "--exact",
                    "session::tests::draw_and_idle_do_not_clone_lut_buffers",
                ])
                .env(CHILD, "1")
                .output()?;
            let stdout = String::from_utf8_lossy(&result.stdout);
            let stderr = String::from_utf8_lossy(&result.stderr);
            assert!(
                result.status.success() && stdout.contains("1 passed"),
                "isolated LUT clone measurement failed:\n{stdout}\n{stderr}"
            );
            return Ok(());
        }
        let table = LutDescriptor::new(3, 0, 8, vec![5.0, 15.0, 25.0]);
        assert!(table.is_ok());
        let Ok(table) = table else {
            unreachable!("three-entry descriptor is in domain");
        };
        let modality_table = LutDescriptor::new(2, 0, 8, vec![1.0, 2.0]);
        assert!(modality_table.is_ok());
        let Ok(modality_table) = modality_table else {
            unreachable!("two-entry descriptor is in domain");
        };
        let modality = ModalityTransform::new(Some(modality_table), Some(1.0), Some(0.0));
        assert!(modality.is_ok());
        let Ok(modality) = modality else {
            unreachable!("modality sequence is in domain");
        };
        let voi = VoiTransform::new(
            Some(table),
            &[40.0],
            &[400.0],
            0,
            VoiFunction::Linear,
            0.0,
            255.0,
        );
        assert!(voi.is_ok());
        let Ok(voi) = voi else {
            unreachable!("sequence window is in domain");
        };
        let chain = LutChain::new(
            modality,
            voi,
            PhotometricInterpretation::Monochrome2,
            PresentationLutEvidence::Absent,
        );
        assert!(chain.is_ok());
        let Ok(chain) = chain else {
            unreachable!("monochrome chain is in domain");
        };
        let presentation = Presentation::new(
            chain,
            PhotometricInterpretation::Monochrome2,
            PresentationLutEvidence::Absent,
            Colormap::Grey,
        );
        let viewport = StackViewport::new(7, presentation, StackSequence::new(&[]));
        let mut session = Session::new(viewport);
        assert!(session.bind_cpu(1.0, 1.0, 1.0).is_ok());
        let before = lut_descriptor_clones();
        let drawn = session.draw_cpu_mono(
            &[Stored(40.0)],
            [1, 1],
            [1, 1],
            RasterQuality::Settled { generation: 0 },
        );
        assert!(drawn.is_ok());
        assert_eq!(lut_descriptor_clones(), before);
        let idle = session.draw_cpu_mono(
            &[Stored(40.0)],
            [1, 1],
            [1, 1],
            RasterQuality::Settled { generation: 0 },
        );
        assert!(idle.is_ok());
        assert_eq!(lut_descriptor_clones(), before);
        Ok(())
    }

    #[test]
    fn cpu_draw_publishes_kind_6_and_a_stale_settle_does_not() {
        let mut session = Session::new(require_viewport(7));
        let device = session.bind_cpu(1.0, 1.0, 1.0);
        assert!(device.is_ok());
        let settled = session.draw_cpu_mono(
            &[Stored(40.0)],
            [1, 1],
            [1, 1],
            RasterQuality::Settled { generation: 0 },
        );
        assert!(settled.is_ok());
        let mut out = vec![0_u8; 16 + 48];
        assert_eq!(session.copy_ring(&mut out), 16);
        let Ok(settled) = settled else {
            unreachable!("the settled draw was asserted");
        };
        assert_ne!(session.publish_cpu_frame(settled.extent), u64::MAX);
        assert_eq!(session.copy_ring(&mut out), 16 + 48);
        assert_eq!(read_u32(&out, 16), KIND_PRESENTED);
        assert_eq!(read_u32(&out, 44), 0);
        assert_eq!(session.begin_cpu_interaction(), Ok(1));
        let interacting =
            session.draw_cpu_mono(&[Stored(40.0)], [1, 1], [1, 1], RasterQuality::Interacting);
        assert!(interacting.is_ok());
        let Ok(interacting) = interacting else {
            unreachable!("the interacting draw was asserted");
        };
        assert_ne!(session.publish_cpu_frame(interacting.extent), u64::MAX);
        assert_eq!(session.copy_ring(&mut out), 16 + 48);
        assert_eq!(read_u32(&out, 44) & 8, 8);
        let stale = session.draw_cpu_mono(
            &[Stored(40.0)],
            [1, 1],
            [1, 1],
            RasterQuality::Settled { generation: 0 },
        );
        assert!(matches!(stale, Err(RasterError::Stale)));
        assert_eq!(session.copy_ring(&mut out), 16);
        assert_eq!(session.viewport().flags() & 8, 8);
    }

    #[test]
    fn a_reduced_presentation_replicates_the_drawn_prefix_across_the_device() {
        let mut session = Session::new(require_viewport(7));
        assert_eq!(session.bind_cpu(4.0, 2.0, 1.0), Ok([4, 2]));
        let mut bytes = Vec::new();
        for step in 1_u16..=24 {
            bytes.extend_from_slice(&(f32::from(step) * 10.0).to_le_bytes());
        }
        let (address, ticket) = slot(&mut session, 96);
        fill(&mut session, address, &bytes);
        assert_eq!(
            session.commit_frame(
                ticket,
                96,
                FrameMeta {
                    viewport: 7,
                    columns: 4,
                    rows: 2,
                    generation: 1,
                },
            ),
            Ok(())
        );
        let draw_buffer = session.cpu_rgba.as_ptr();
        let seeded = session.draw_committed_rgb();
        assert!(matches!(seeded, Ok(result) if result.wrote && result.extent == [4, 2]));
        // A full draw publishes by exchanging the two pre-sized buffers.
        assert_eq!(session.presented_frame().as_ptr(), draw_buffer);
        assert_eq!(session.cpu_frame(), session.presented_frame());
        let before = session.presented_frame().to_vec();
        assert_eq!(before.len(), 32);
        // The seeded frame must be nonuniform on both axes, or a replication
        // that stops short would leave a tail that already equals the prefix.
        let mut cells = before.chunks_exact(4);
        let first = cells.next();
        let second = cells.next();
        let third = cells.next();
        let fourth = cells.next();
        let fifth = cells.next();
        let sixth = cells.next();
        assert!(first.is_some() && second.is_some() && third.is_some() && fourth.is_some());
        assert!(fifth.is_some() && sixth.is_some());
        assert_ne!(first, second);
        assert_ne!(third, fourth);
        assert_ne!(fifth, sixth);

        assert!(session.begin_cpu_interaction().is_ok());
        let reduced = session.draw_cpu_mono(
            &[
                Stored(10.0),
                Stored(20.0),
                Stored(30.0),
                Stored(40.0),
                Stored(50.0),
                Stored(60.0),
                Stored(70.0),
                Stored(80.0),
            ],
            [4, 2],
            [1, 1],
            RasterQuality::Interacting,
        );
        assert!(matches!(reduced, Ok(result) if result.wrote && result.extent == [1, 1]));
        let frame = session.cpu_frame();
        let Some(prefix) = frame.get(..4) else {
            unreachable!("the reduced draw wrote four bytes");
        };
        let presented = session.presented_frame();
        assert_eq!(presented.len(), 32);
        for cell in presented.chunks_exact(4) {
            assert_eq!(cell, prefix, "each device cell is the drawn prefix");
        }

        // Kind 6 carries the drawn extent, not the device extent.
        let mut out = vec![0_u8; 16 + 48];
        assert_ne!(session.publish_cpu_frame([1, 1]), u64::MAX);
        assert_eq!(session.copy_ring(&mut out), 16 + 48);
        assert_eq!(read_u32(&out, 16), KIND_PRESENTED);
        assert_eq!(read_u32(&out, 36), 1);
        assert_eq!(read_u32(&out, 40), 1);
        assert_eq!(session.cpu_device(), Ok([4, 2]));
    }

    #[test]
    fn a_committed_frame_draws_without_publishing_kind_6() {
        let mut session = Session::new(require_viewport(7));
        assert!(session.bind_cpu(1.0, 1.0, 1.0).is_ok());
        let sample = 40.0_f32.to_le_bytes();
        let (address, ticket) = slot(&mut session, 4);
        fill(&mut session, address, &sample);
        assert_eq!(
            session.commit_frame(
                ticket,
                4,
                FrameMeta {
                    viewport: 7,
                    columns: 1,
                    rows: 1,
                    generation: 1,
                },
            ),
            Ok(())
        );
        let drawn = session.draw_committed_mono();
        assert!(matches!(drawn, Ok(result) if result.wrote && result.extent == [1, 1]));
        let mut out = vec![0_u8; 16 + 48];
        assert_eq!(session.copy_ring(&mut out), 16);
        let Ok(drawn) = drawn else {
            unreachable!("the committed draw was asserted");
        };
        assert_ne!(session.publish_cpu_frame(drawn.extent), u64::MAX);
        assert_eq!(session.copy_ring(&mut out), 16 + 48);
        assert_eq!(read_u32(&out, 16), KIND_PRESENTED);
        let idle = session.draw_committed_mono();
        assert!(matches!(idle, Ok(result) if !result.wrote));
        assert_eq!(session.copy_ring(&mut out), 16);
    }

    #[test]
    fn release_bulk_drops_only_the_current_ticket() {
        let mut session = Session::new(require_viewport(7));
        let (address, ticket) = slot(&mut session, 4);
        fill(&mut session, address, &[1, 2, 3, 4]);
        assert!(!session.release_bulk(0));
        assert!(!session.release_bulk(ticket.wrapping_add(1)));
        assert_eq!(session.bulk_ticket(), ticket);
        assert!(session.bulk_mut(address).is_some());
        assert!(session.release_bulk(ticket));
        assert_eq!(session.bulk_ticket(), 0);
        assert!(session.bulk_mut(address).is_none());
        let (_again, again_ticket) = slot(&mut session, 4);
        assert_ne!(again_ticket, ticket);
        assert!(session.release_bulk(again_ticket));
        assert_eq!(session.bulk_ticket(), 0);
    }

    #[test]
    fn a_deferred_presentation_stays_retryable_until_it_is_accepted() {
        let mut session = Session::new(require_viewport(7));
        assert!(session.bind_cpu(1.0, 1.0, 1.0).is_ok());
        let sample = 40.0_f32.to_le_bytes();
        let (address, ticket) = slot(&mut session, 4);
        fill(&mut session, address, &sample);
        assert_eq!(
            session.commit_frame(
                ticket,
                4,
                FrameMeta {
                    viewport: 7,
                    columns: 1,
                    rows: 1,
                    generation: 1,
                },
            ),
            Ok(())
        );
        let drawn = session.draw_committed_mono();
        assert!(matches!(drawn, Ok(result) if result.wrote && result.extent == [1, 1]));
        assert_eq!(session.cpu_frame(), &[255, 255, 255, 255]);
        assert_eq!(session.viewport().flags() & 8, 0);
        assert!(session.defer_cpu_presentation().is_ok());
        assert_eq!(session.viewport().flags() & 8, 8);
        let retry = session.draw_committed_mono();
        assert!(matches!(retry, Ok(result) if result.wrote));
        assert_eq!(session.cpu_frame(), &[255, 255, 255, 255]);
        assert!(session.defer_cpu_presentation().is_ok());
        assert!(session.accept_cpu_presentation().is_ok());
        assert_eq!(session.viewport().flags() & 8, 0);
        let idle = session.draw_committed_mono();
        assert!(matches!(idle, Ok(result) if !result.wrote));
        let mut out = vec![0_u8; 16 + 48];
        assert_eq!(session.copy_ring(&mut out), 16);
    }

    #[test]
    fn committed_rgb_replicates_the_reduced_sample_and_settles_latest() {
        // Identity view, source 2 by 1, device 2 by 1, dpr 1.
        // Unfitted origin is 0.5 CSS pixels and the raster adds that half
        // back, so the image coordinate equals CSS. Full columns sample
        // 0.5 and 1.5, which are stored columns 0 and 1. The reduced centre
        // samples CSS 1.0, which is stored column 1. Exact channel values
        // in 0..=255 stay those bytes. Alpha is 255.
        assert_eq!(super::reduced_extent([2, 1]), Ok([1, 1]));
        assert_eq!(super::reduced_extent([1, 1]), Ok([1, 1]));
        assert_eq!(super::reduced_extent([3, 4]), Ok([1, 2]));
        assert!(matches!(
            super::reduced_extent([0, 1]),
            Err(RasterError::Extent)
        ));

        let mut session = Session::new(require_viewport(7));
        assert!(session.bind_cpu(2.0, 1.0, 1.0).is_ok());
        assert_eq!(session.cpu_device(), Ok([2, 1]));
        assert_eq!(session.interaction_target(), Ok([1, 1]));
        let mut bytes = Vec::new();
        for value in [10.0_f32, 20.0, 30.0, 40.0, 50.0, 60.0] {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        let (address, ticket) = slot(&mut session, 24);
        fill(&mut session, address, &bytes);
        assert_eq!(
            session.commit_frame(
                ticket,
                24,
                FrameMeta {
                    viewport: 7,
                    columns: 2,
                    rows: 1,
                    generation: 1,
                },
            ),
            Ok(())
        );
        assert_eq!(session.viewport().generation(), 1);
        assert!(matches!(
            session.select_supported_color(0),
            Err(RasterError::Unavailable)
        ));
        assert!(matches!(
            session.select_supported_color(2),
            Err(RasterError::Unavailable)
        ));
        assert_eq!(session.cpu_allocations(), 0);
        assert_eq!(session.cpu_frame(), &[0, 0, 0, 0, 0, 0, 0, 0]);
        assert!(session.select_supported_color(1).is_ok());
        assert_eq!(session.cpu_allocations(), 0);

        let full = [10, 20, 30, 255, 40, 50, 60, 255];
        let settled = session.draw_committed_rgb();
        assert!(matches!(
            settled,
            Ok(result) if result.wrote && result.extent == [2, 1] && result.generation == 1 && !result.refining
        ));
        assert_eq!(session.cpu_frame(), &full);
        assert_eq!(session.presented_frame(), &full);
        assert_eq!(session.viewport().flags() & 8, 0);
        let allocations = session.cpu_allocations();
        // Nearest colour reserve grows the RGB scratch only.
        assert_eq!(allocations, 1);
        let present_capacity = session.cpu_present.capacity();

        let rejected = session.draw_committed_mono();
        assert!(matches!(rejected, Err(RasterError::Length)));
        assert_eq!(session.cpu_frame(), &full);
        assert_eq!(session.presented_frame(), &full);
        assert_eq!(session.viewport().generation(), 1);
        assert_eq!(session.viewport().flags() & 8, 0);
        assert_eq!(session.cpu_allocations(), allocations);

        let reduced = session.draw_interaction();
        assert!(matches!(
            reduced,
            Ok(result) if result.wrote && result.extent == [1, 1] && result.generation == 2 && result.refining
        ));
        assert_eq!(session.cpu_frame(), &[40, 50, 60, 255, 0, 0, 0, 0]);
        assert_eq!(
            session.presented_frame(),
            &[40, 50, 60, 255, 40, 50, 60, 255]
        );
        assert_eq!(session.viewport().flags() & 8, 8);
        assert_eq!(session.viewport().generation(), 2);
        assert_eq!(session.cpu_allocations(), allocations);
        assert_eq!(session.cpu_present.capacity(), present_capacity);

        let stale = session.draw_cpu_rgb(
            &[
                Stored(10.0),
                Stored(20.0),
                Stored(30.0),
                Stored(40.0),
                Stored(50.0),
                Stored(60.0),
            ],
            [2, 1],
            [2, 1],
            RasterQuality::Settled { generation: 1 },
        );
        assert!(matches!(stale, Err(RasterError::Stale)));
        assert_eq!(
            session.presented_frame(),
            &[40, 50, 60, 255, 40, 50, 60, 255]
        );
        assert_eq!(session.cpu_frame(), &[40, 50, 60, 255, 0, 0, 0, 0]);

        let latest = session.draw_settled_committed();
        assert!(matches!(
            latest,
            Ok(result) if result.wrote && result.extent == [2, 1] && result.generation == 2
        ));
        assert_eq!(session.cpu_frame(), &full);
        assert_eq!(session.presented_frame(), &full);
        assert!(session.defer_cpu_presentation().is_ok());
        assert_eq!(session.viewport().flags() & 8, 8);
        assert!(session.accept_cpu_presentation().is_ok());
        assert_eq!(session.viewport().flags() & 8, 0);
        let idle = session.draw_settled_committed();
        assert!(matches!(
            idle,
            Ok(result) if !result.wrote && result.generation == 2 && result.extent == [0, 0]
        ));
        assert_eq!(session.cpu_frame(), &full);
        assert_eq!(session.presented_frame(), &full);
        assert_eq!(session.cpu_allocations(), allocations);
        assert_eq!(session.cpu_present.capacity(), present_capacity);
        assert!(matches!(
            session.select_supported_color(0),
            Err(RasterError::Unavailable)
        ));
        assert_eq!(session.cpu_frame(), &full);
        assert_eq!(session.presented_frame(), &full);

        invert_committed(&mut session);
        assert_eq!(session.viewport().generation(), 3);
        assert_eq!(session.viewport().flags() & 9, 9);
        assert_eq!(session.cpu_frame(), &full);
        let rejected_again = session.draw_committed_mono();
        assert!(matches!(rejected_again, Err(RasterError::Length)));
        assert_eq!(session.cpu_frame(), &full);
        assert_eq!(session.presented_frame(), &full);
        assert_eq!(session.viewport().generation(), 3);
        assert_eq!(session.viewport().flags() & 9, 9);
        let after_invalidation = session.draw_interaction();
        assert!(matches!(
            after_invalidation,
            Ok(result) if result.wrote && result.extent == [1, 1] && result.generation == 4 && result.refining
        ));
        // F-301. Colour invert is off by default, so the invert leaves
        // colour as stored.
        assert_eq!(
            session.presented_frame(),
            &[40, 50, 60, 255, 40, 50, 60, 255]
        );
        assert_eq!(session.viewport().generation(), 4);
        let restored = session.draw_committed_rgb();
        assert!(matches!(
            restored,
            Ok(result) if result.wrote && result.extent == [2, 1] && result.generation == 4 && !result.refining
        ));
        assert_eq!(session.cpu_frame(), &full);
        assert_eq!(session.presented_frame(), &full);
        assert_eq!(session.viewport().flags() & 8, 0);
        assert_eq!(session.viewport().flags() & 1, 1);
        assert_eq!(session.cpu_allocations(), allocations);
    }

    #[test]
    fn a_rejected_colour_request_keeps_the_monochrome_route() {
        let mut session = Session::new(require_viewport(7));
        assert!(session.bind_cpu(1.0, 1.0, 1.0).is_ok());
        commit_stored(&mut session, &[40.0], 1, 1, 1);
        let settled = session.draw_committed_mono();
        assert!(matches!(
            settled,
            Ok(result) if result.wrote && result.extent == [1, 1] && result.generation == 1 && !result.refining
        ));
        assert_eq!(session.cpu_frame(), &[255, 255, 255, 255]);
        assert_eq!(session.cpu_allocations(), 0);

        let rejected = session.draw_committed_rgb();
        assert!(matches!(rejected, Err(RasterError::Length)));
        assert_eq!(session.cpu_frame(), &[255, 255, 255, 255]);
        assert_eq!(session.viewport().generation(), 1);
        assert_eq!(session.viewport().flags() & 8, 0);
        assert_eq!(session.cpu_allocations(), 0);

        let interaction = session.draw_interaction();
        assert!(matches!(
            interaction,
            Ok(result) if result.wrote && result.extent == [1, 1] && result.generation == 2 && result.refining
        ));
        assert_eq!(session.cpu_frame(), &[255, 255, 255, 255]);
        assert_eq!(session.viewport().flags() & 8, 8);
        let recovered = session.draw_committed_mono();
        assert!(matches!(
            recovered,
            Ok(result) if result.wrote && result.extent == [1, 1] && result.generation == 2 && !result.refining
        ));
        assert_eq!(session.cpu_frame(), &[255, 255, 255, 255]);
        assert_eq!(session.viewport().flags() & 8, 0);

        let mut invalidated = Session::new(require_viewport(7));
        assert!(invalidated.bind_cpu(1.0, 1.0, 1.0).is_ok());
        commit_stored(&mut invalidated, &[40.0], 1, 1, 1);
        assert!(invalidated.draw_committed_mono().is_ok());
        invert_committed(&mut invalidated);
        assert_eq!(invalidated.viewport().generation(), 2);
        assert_eq!(invalidated.viewport().flags() & 9, 9);
        assert_eq!(invalidated.cpu_frame(), &[255, 255, 255, 255]);
        let refused = invalidated.draw_committed_rgb();
        assert!(matches!(refused, Err(RasterError::Length)));
        assert_eq!(invalidated.viewport().generation(), 2);
        assert_eq!(invalidated.viewport().flags() & 9, 9);
        assert_eq!(invalidated.cpu_frame(), &[255, 255, 255, 255]);
        assert_eq!(invalidated.cpu_allocations(), 0);
        let drawn = invalidated.draw_interaction();
        assert!(matches!(
            drawn,
            Ok(result) if result.wrote && result.extent == [1, 1] && result.generation == 3 && result.refining
        ));
        assert_eq!(invalidated.cpu_frame(), &[0, 0, 0, 255]);
        assert_eq!(invalidated.viewport().flags() & 9, 9);
        let settled_again = invalidated.draw_committed_mono();
        assert!(matches!(
            settled_again,
            Ok(result) if result.wrote && result.generation == 3 && !result.refining
        ));
        assert_eq!(invalidated.cpu_frame(), &[0, 0, 0, 255]);
        assert_eq!(invalidated.viewport().flags() & 1, 1);
        assert_eq!(invalidated.viewport().flags() & 8, 0);
    }

    #[test]
    fn an_incompatible_interaction_does_not_bump_the_generation() {
        let mut session = Session::new(require_viewport(7));
        assert!(session.bind_cpu(1.0, 1.0, 1.0).is_ok());
        commit_stored(&mut session, &[10.0, 20.0, 30.0], 1, 1, 1);
        let settled = session.draw_committed_rgb();
        assert!(matches!(settled, Ok(result) if result.wrote && result.generation == 1));
        assert_eq!(session.cpu_frame(), &[10, 20, 30, 255]);
        let allocations = session.cpu_allocations();
        // Nearest colour reserve grows the RGB scratch only.
        assert_eq!(allocations, 1);
        commit_stored(&mut session, &[40.0], 1, 1, 1);
        assert_eq!(session.viewport().generation(), 2);
        assert_eq!(session.viewport().flags() & 8, 8);
        assert_eq!(session.cpu_frame(), &[10, 20, 30, 255]);
        let refused = session.draw_interaction();
        assert!(matches!(refused, Err(RasterError::Length)));
        assert_eq!(session.viewport().generation(), 2);
        assert_eq!(session.viewport().flags() & 8, 8);
        assert_eq!(session.cpu_frame(), &[10, 20, 30, 255]);
        assert_eq!(session.cpu_allocations(), allocations);
        let recovered = session.draw_committed_mono();
        assert!(matches!(
            recovered,
            Ok(result) if result.wrote && result.extent == [1, 1] && result.generation == 2 && !result.refining
        ));
        assert_eq!(session.cpu_frame(), &[255, 255, 255, 255]);
        assert_eq!(session.viewport().flags() & 8, 0);
    }

    /// F-301 AC6, the colour invert on the stack's RGB route, PS3.3
    /// C.11.6.1 and D-29.
    ///
    /// One 1 by 1 interleaved RGB frame storing (10, 128, 250), device 1 by
    /// 1 at ratio 1. Colour is shown as stored, so the window is D-29's
    /// identity pair, centre 128 and width 256. PS3.3 C.11.2.1.2 LINEAR
    /// there has c' = 127.5 and w' = 255, so y = ((x - 127.5) / 255 +
    /// 0.5) times 255 = x and each channel stays itself. PS3.3 C.11.6.1 INVERSE over
    /// 0 to 255 then gives 255 - y: (245, 127, 5). Invert off keeps the
    /// stored bytes exactly. A monochrome window sent to the session never
    /// reaches a colour frame.
    #[test]
    fn rgb_invert_draws_255_minus_each_stored_channel_and_ignores_the_window() {
        let mut session = Session::new(require_viewport(7));
        assert!(session.bind_cpu(1.0, 1.0, 1.0).is_ok());
        let mut bytes = Vec::new();
        for value in [10.0_f32, 128.0, 250.0] {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        let (address, ticket) = slot(&mut session, 12);
        fill(&mut session, address, &bytes);
        let meta = FrameMeta {
            viewport: 7,
            columns: 1,
            rows: 1,
            generation: 1,
        };
        assert_eq!(session.commit_frame(ticket, 12, meta), Ok(()));
        assert!(session.select_supported_color(1).is_ok());
        assert!(session.draw_committed_rgb().is_ok());
        assert_eq!(session.cpu_frame(), &[10, 128, 250, 255]);
        // Off by default: an invert leaves colour as stored, the remote
        // route's refusal. Then the stack view's setting turns it on.
        invert_committed(&mut session);
        assert!(session.draw_committed_rgb().is_ok());
        assert_eq!(session.cpu_frame(), &[10, 128, 250, 255]);
        let bytes = command_bytes(9, &[0]);
        let len = u32::try_from(bytes.len()).unwrap_or(0);
        let (address, ticket) = slot(&mut session, len);
        fill(&mut session, address, &bytes);
        assert_ne!(session.apply_commands(ticket, len), 0);
        session.set_colour_invert(true);
        assert!(session.draw_committed_rgb().is_ok());
        assert_eq!(session.cpu_frame(), &[10, 128, 250, 255]);

        // Centre 40, width 400, LINEAR: a window a monochrome frame would
        // draw through. Whether the session keeps it or not, colour does
        // not read it.
        let mut window = Vec::new();
        window.extend_from_slice(&40.0_f64.to_le_bytes());
        window.extend_from_slice(&400.0_f64.to_le_bytes());
        window.push(0);
        let bytes = command_bytes(7, &window);
        let len = u32::try_from(bytes.len()).unwrap_or(0);
        let (address, ticket) = slot(&mut session, len);
        fill(&mut session, address, &bytes);
        let _applied = session.apply_commands(ticket, len);
        assert!(session.draw_committed_rgb().is_ok());
        assert_eq!(session.cpu_frame(), &[10, 128, 250, 255]);

        invert_committed(&mut session);
        assert!(session.draw_committed_rgb().is_ok());
        assert_eq!(session.cpu_frame(), &[245, 127, 5, 255]);
        assert_eq!(session.presented_frame(), &[245, 127, 5, 255]);
        // The interaction draw reads the same route and the same invert.
        assert!(session.draw_interaction().is_ok());
        assert_eq!(session.cpu_frame(), &[245, 127, 5, 255]);

        let bytes = command_bytes(9, &[0]);
        let len = u32::try_from(bytes.len()).unwrap_or(0);
        let (address, ticket) = slot(&mut session, len);
        fill(&mut session, address, &bytes);
        assert_ne!(session.apply_commands(ticket, len), 0);
        assert!(session.draw_committed_rgb().is_ok());
        assert_eq!(session.cpu_frame(), &[10, 128, 250, 255]);
    }

    /// F-301 AC19, the session half of `clearCpuCanvas`. The cleared
    /// session holds no committed frame, so a settle, an interaction and
    /// a resize draw nothing, and the drawn and presented bytes read zero.
    /// The cache is the caller's to release and stays.
    #[test]
    fn clear_cpu_source_drops_the_committed_frame_and_the_drawn_bytes() {
        let mut session = Session::new(require_viewport(7));
        assert!(session.bind_cpu(2.0, 1.0, 1.0).is_ok());
        commit_stored(&mut session, &[40.0, 80.0], 2, 1, 1);
        assert!(session.draw_committed_mono().is_ok());
        assert_ne!(session.presented_frame(), &[0_u8; 8]);
        session.clear_cpu_source();
        assert!(session.last_meta().is_none());
        assert!(session.stored_samples().is_empty());
        assert_eq!(session.cpu_frame(), &[0_u8; 8]);
        assert_eq!(session.presented_frame(), &[0_u8; 8]);
        assert!(matches!(
            session.draw_settled_committed(),
            Err(RasterError::Canvas)
        ));
        assert!(matches!(
            session.draw_interaction(),
            Err(RasterError::Canvas)
        ));
        assert!(session.resize_cpu(4.0, 2.0, 1.0).is_ok());
        assert!(matches!(
            session.draw_committed_mono(),
            Err(RasterError::Canvas)
        ));
        // A later commit draws again.
        commit_stored(&mut session, &[40.0, 80.0], 2, 1, 2);
        assert!(session.draw_committed_mono().is_ok());
    }

    fn commit_stored(
        session: &mut Session,
        samples: &[f32],
        columns: u32,
        rows: u32,
        generation: u32,
    ) {
        let mut bytes = Vec::new();
        for value in samples {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        let len = u32::try_from(bytes.len()).unwrap_or(0);
        let (address, ticket) = slot(session, len);
        fill(session, address, &bytes);
        assert_eq!(
            session.commit_frame(
                ticket,
                len,
                FrameMeta {
                    viewport: 7,
                    columns,
                    rows,
                    generation,
                },
            ),
            Ok(())
        );
    }

    fn invert_committed(session: &mut Session) {
        let bytes = command_bytes(9, &[1]);
        let len = u32::try_from(bytes.len()).unwrap_or(0);
        let (address, ticket) = slot(session, len);
        fill(session, address, &bytes);
        assert_ne!(session.apply_commands(ticket, len), 0);
    }

    #[test]
    fn configured_stack_rejects_neighbours_and_old_epochs_without_publishing() {
        let mut session = Session::new(require_viewport(7));
        assert!(session.bind_cpu(1.0, 1.0, 1.0).is_ok());
        let keys: Vec<u8> = [7_u32, 3_u32]
            .into_iter()
            .flat_map(|frame| {
                let mut key = 5_u64.to_le_bytes().to_vec();
                key.extend_from_slice(&2_u32.to_le_bytes());
                key.extend_from_slice(&frame.to_le_bytes());
                key
            })
            .collect();
        let (ptr, ticket) = slot(&mut session, 32);
        fill(&mut session, ptr, &keys);
        let epoch = session.configure_stack(ticket, 32).unwrap_or(0);
        assert_ne!(epoch, 0);
        assert_eq!(
            session.viewport().scroll().displayed_key(),
            Some(FrameKey::new(SeriesId(5), 2, 7))
        );
        assert_eq!(session.viewport().flags() & 2, 2);
        assert!(matches!(
            session.draw_committed_mono(),
            Err(RasterError::Canvas)
        ));
        let meta = FrameMeta {
            viewport: 7,
            columns: 1,
            rows: 1,
            generation: 0,
        };
        let (ptr, ticket) = slot(&mut session, 4);
        fill(&mut session, ptr, &40_f32.to_le_bytes());
        assert_eq!(
            session.commit_selected_frame(ticket, 4, meta, 0, epoch),
            Ok(())
        );
        assert!(session.draw_committed_mono().is_ok());
        assert_eq!(session.cpu_frame(), &[255, 255, 255, 255]);
        let scroll = command_bytes(11, &1_i32.to_le_bytes());
        let len = u32::try_from(scroll.len()).unwrap_or(0);
        let (ptr, ticket) = slot(&mut session, len);
        fill(&mut session, ptr, &scroll);
        assert_eq!(session.apply_commands(ticket, len), 1);
        assert_eq!(
            session.viewport().scroll().displayed_key(),
            Some(FrameKey::new(SeriesId(5), 2, 3))
        );
        assert_eq!(session.viewport().flags() & 2, 2);
        assert!(matches!(
            session.draw_committed_mono(),
            Err(RasterError::Canvas)
        ));
        let (ptr, ticket) = slot(&mut session, 4);
        fill(&mut session, ptr, &40_f32.to_le_bytes());
        assert_eq!(
            session.commit_selected_frame(ticket, 4, meta, 0, epoch),
            Err(SessionError::Selection)
        );
        assert!(session.last_frame().is_empty());
        assert_eq!(session.bulk_ticket(), 0);
        let (ptr, ticket) = slot(&mut session, 4);
        fill(&mut session, ptr, &0_f32.to_le_bytes());
        assert_eq!(
            session.commit_selected_frame(ticket, 4, meta, 1, epoch),
            Ok(())
        );
        assert!(session.draw_committed_mono().is_ok());
        assert_eq!(session.cpu_frame(), &[0, 0, 0, 255]);
        let (ptr, ticket) = slot(&mut session, 32);
        fill(&mut session, ptr, &keys);
        let next = session.configure_stack(ticket, 32).unwrap_or(0);
        assert_ne!(epoch, next);
        let (ptr, ticket) = slot(&mut session, 4);
        fill(&mut session, ptr, &40_f32.to_le_bytes());
        assert_eq!(
            session.commit_selected_frame(ticket, 4, meta, 0, epoch),
            Err(SessionError::Selection)
        );
        let (ptr, ticket) = slot(&mut session, 4);
        fill(&mut session, ptr, &40_f32.to_le_bytes());
        assert_eq!(
            session.commit_selected_frame(ticket, 4, meta, 0, next),
            Ok(())
        );
        assert_eq!(session.viewport().flags() & 2, 0);
    }

    #[test]
    fn malformed_stack_and_foreign_tickets_preserve_the_installed_sequence() {
        let mut session = Session::new(require_viewport(7));
        let mut key = 1_u64.to_le_bytes().to_vec();
        key.extend_from_slice(&2_u32.to_le_bytes());
        key.extend_from_slice(&3_u32.to_le_bytes());
        let (ptr, ticket) = slot(&mut session, 16);
        fill(&mut session, ptr, &key);
        let epoch = session.configure_stack(ticket, 16).unwrap_or(0);
        let (ptr, ticket) = slot(&mut session, 17);
        fill(&mut session, ptr, &[0_u8; 17]);
        assert_eq!(
            session.configure_stack(ticket.wrapping_add(1), 17),
            Err(SessionError::Stale)
        );
        assert_eq!(session.bulk_ticket(), ticket);
        assert_eq!(
            session.configure_stack(ticket, 17),
            Err(SessionError::Length)
        );
        let (_zero, zero_ticket) = slot(&mut session, 0);
        assert_ne!(zero_ticket, 0);
        assert_eq!(
            session.configure_stack(zero_ticket, 0),
            Err(SessionError::Length)
        );
        assert_eq!(session.stack_epoch, epoch);
        assert_eq!(
            session.viewport().scroll().displayed_key(),
            Some(FrameKey::new(SeriesId(1), 2, 3))
        );
        let (ptr, ticket) = slot(&mut session, 4);
        fill(&mut session, ptr, &40_f32.to_le_bytes());
        let meta = FrameMeta {
            viewport: 7,
            columns: 1,
            rows: 1,
            generation: 0,
        };
        assert_eq!(
            session.commit_frame(ticket, 4, meta),
            Err(SessionError::Selection)
        );
        assert_eq!(session.bulk_ticket(), 0);
    }

    fn command_bytes(kind: u16, payload: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&kind.to_le_bytes());
        out.extend_from_slice(&7_u16.to_le_bytes());
        let len = u32::try_from(payload.len()).unwrap_or(0);
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(payload);
        out
    }

    fn settle_generation_zero(session: &mut Session) {
        let drawn = session.draw_cpu_mono(
            &[Stored(40.0)],
            [1, 1],
            [1, 1],
            RasterQuality::Settled { generation: 0 },
        );
        assert!(matches!(drawn, Ok(result) if result.wrote));
    }

    fn assert_next_settle_writes(session: &mut Session) {
        let generation = session.viewport().generation();
        let stale = session.draw_cpu_mono(
            &[Stored(40.0)],
            [1, 1],
            [1, 1],
            RasterQuality::Settled { generation: 0 },
        );
        assert!(matches!(stale, Err(RasterError::Stale)));
        let drawn = session.draw_cpu_mono(
            &[Stored(40.0)],
            [1, 1],
            [1, 1],
            RasterQuality::Settled { generation },
        );
        assert!(matches!(drawn, Ok(result) if result.wrote && result.extent == [1, 1]));
        let idle = session.draw_cpu_mono(
            &[Stored(40.0)],
            [1, 1],
            [1, 1],
            RasterQuality::Settled { generation },
        );
        assert!(matches!(idle, Ok(result) if !result.wrote && result.extent == [0, 0]));
    }

    #[test]
    fn a_successful_command_or_frame_invalidates_the_settled_cpu_frame() {
        let cases = [
            command_bytes(9, &[1]),
            command_bytes(7, &{
                let mut payload = Vec::new();
                payload.extend_from_slice(&50.0_f64.to_le_bytes());
                payload.extend_from_slice(&200.0_f64.to_le_bytes());
                payload.push(0);
                payload
            }),
            command_bytes(3, &2.0_f64.to_le_bytes()),
            command_bytes(11, &1_i32.to_le_bytes()),
        ];
        for bytes in cases {
            let mut session = Session::new(require_viewport(7));
            assert!(session.bind_cpu(1.0, 1.0, 1.0).is_ok());
            settle_generation_zero(&mut session);
            let (address, ticket) = slot(&mut session, u32::try_from(bytes.len()).unwrap_or(0));
            fill(&mut session, address, &bytes);
            assert_ne!(
                session.apply_commands(ticket, u32::try_from(bytes.len()).unwrap_or(0)),
                0
            );
            assert_next_settle_writes(&mut session);
        }

        let mut session = Session::new(require_viewport(7));
        assert!(session.bind_cpu(1.0, 1.0, 1.0).is_ok());
        settle_generation_zero(&mut session);
        let (address, ticket) = slot(&mut session, 4);
        fill(&mut session, address, &[1, 2, 3, 4]);
        let meta = FrameMeta {
            viewport: 7,
            columns: 1,
            rows: 1,
            generation: 0,
        };
        assert_eq!(session.commit_frame(ticket, 4, meta), Ok(()));
        assert_next_settle_writes(&mut session);

        let mut refused = Session::new(require_viewport(7));
        assert!(refused.bind_cpu(1.0, 1.0, 1.0).is_ok());
        settle_generation_zero(&mut refused);
        let (address, ticket) = slot(&mut refused, 0);
        assert_ne!(address, 0);
        assert_eq!(refused.apply_commands(ticket, 0), 0);
        let idle = refused.draw_cpu_mono(
            &[Stored(40.0)],
            [1, 1],
            [1, 1],
            RasterQuality::Settled { generation: 0 },
        );
        assert!(matches!(idle, Ok(result) if !result.wrote));
        let (bad_address, bad_ticket) = slot(&mut refused, 4);
        fill(&mut refused, bad_address, &[9, 9, 9, 9]);
        assert_eq!(refused.apply_commands(0, 4), 0);
        assert_eq!(refused.bulk_ticket(), bad_ticket);
        let still = refused.draw_cpu_mono(
            &[Stored(40.0)],
            [1, 1],
            [1, 1],
            RasterQuality::Settled { generation: 0 },
        );
        assert!(matches!(still, Ok(result) if !result.wrote));
    }

    #[test]
    fn presentation_cell_index_uses_the_full_product() {
        assert_eq!(super::cell_index(1, 4, 2), Ok(0));
        assert_eq!(super::cell_index(3, 4, 2), Ok(1));
        assert_eq!(super::cell_index(65536, 65537, 65537), Ok(65536));
        assert_eq!(super::cell_index(92683, 92684, 46342), Ok(46341));

        let drawn_width = 46_342_u32;
        let device_width = 92_684_u32;
        let drawn_bytes = usize::try_from(drawn_width).unwrap_or(0).saturating_mul(4);
        let device_bytes = usize::try_from(device_width).unwrap_or(0).saturating_mul(4);
        let mut source = vec![0_u8; drawn_bytes];
        let mut destination = vec![0_u8; device_bytes];
        let correct = usize::try_from(46_341_u32).unwrap_or(0).saturating_mul(4);
        let previous = usize::try_from(46_339_u32).unwrap_or(0).saturating_mul(4);
        let Some(correct_px) = source.get_mut(correct..correct + 4) else {
            unreachable!("drawn buffer holds the covering cell");
        };
        correct_px.copy_from_slice(&[1, 2, 3, 4]);
        let Some(previous_px) = source.get_mut(previous..previous + 4) else {
            unreachable!("drawn buffer holds the previous cell");
        };
        previous_px.copy_from_slice(&[9, 9, 9, 9]);
        assert!(
            super::replicate_cells(
                [drawn_width, 1],
                [device_width, 1],
                &source,
                &mut destination,
            )
            .is_ok()
        );
        let at = usize::try_from(92_683_u32).unwrap_or(0).saturating_mul(4);
        assert_eq!(destination.get(at..at + 4), Some(&[1, 2, 3, 4][..]));
    }

    /// F-231's session frame cache. The byte figures are the plan's
    /// hand-computed values: a 512 by 512 frame at one `Stored` per sample is
    /// 512 * 512 * 4 = 1,048,576 bytes, from Rows and Columns in DICOM PS3.3
    /// C.7.6.3.1.
    mod session_cache {
        use ocelli_cache::{
            CommittedSource, ContentId, FrameKey, ImageCache, KIND_BUDGET_CHANGED, KIND_DISPLACED,
            KIND_EVICTED, KIND_PRESSURE, KIND_REFUSED, KIND_RELEASED, SeriesId,
        };
        use ocelli_core::Stored;

        use super::{FrameMeta, LutDescriptor, Session, SessionError};
        use super::{KIND_PRESENTED, command_bytes, fill, require_viewport, slot};

        /// One frame of the plan's fixtures: 1,048,576 bytes at 512 by 512.
        const FRAME_BYTES: usize = 1_048_576;

        /// Contents that differ above the 32-bit half, so a u32 truncation
        /// anywhere on the path collides them and goes red.
        const CONTENTS: [u64; 4] = [0x1_0000_0001, 0x1_0000_0002, 0x1_0000_0003, 0x1_0000_0004];

        fn key(series: u64, instance: u32) -> FrameKey {
            FrameKey::new(SeriesId(series), instance, 0)
        }

        fn stack_bytes(keys: &[FrameKey]) -> Vec<u8> {
            let mut raw = Vec::new();
            for frame_key in keys {
                raw.extend_from_slice(&frame_key.series.0.to_le_bytes());
                raw.extend_from_slice(&frame_key.instance.to_le_bytes());
                raw.extend_from_slice(&frame_key.frame.to_le_bytes());
            }
            raw
        }

        /// Install `keys` and return the new epoch. Refusal is an `assert`.
        fn install_stack(session: &mut Session, keys: &[FrameKey]) -> u32 {
            let raw = stack_bytes(keys);
            let len = u32::try_from(raw.len()).unwrap_or(0);
            let (address, ticket) = slot(session, len);
            fill(session, address, &raw);
            let epoch = session.configure_stack(ticket, len).unwrap_or(0);
            assert_ne!(epoch, 0);
            epoch
        }

        /// A session with a CPU raster bound and `keys` installed at the
        /// default budget of zero, which is off.
        fn cached_session(keys: &[FrameKey]) -> (Session, u32) {
            let mut session = Session::new(require_viewport(7));
            assert!(session.bind_cpu(1.0, 1.0, 1.0).is_ok());
            let epoch = install_stack(&mut session, keys);
            (session, epoch)
        }

        /// Commit `samples` as one `columns` by `rows` frame at `index` with
        /// `content` naming the bytes. Refusal is an `assert`.
        fn commit_at(
            session: &mut Session,
            index: u32,
            epoch: u32,
            content: u64,
            columns: u32,
            rows: u32,
            samples: &[f32],
        ) {
            let mut bytes = Vec::new();
            for value in samples {
                bytes.extend_from_slice(&value.to_le_bytes());
            }
            let len = u32::try_from(bytes.len()).unwrap_or(0);
            let (address, ticket) = slot(session, len);
            fill(session, address, &bytes);
            let meta = FrameMeta {
                viewport: 7,
                columns,
                rows,
                generation: 0,
            };
            assert_eq!(
                session.commit_cached_frame(ticket, len, meta, index, epoch, content),
                Ok(())
            );
        }

        /// Prefetch `samples` as one `columns` by `rows` frame at `index`
        /// with `content` naming the bytes, F-301's cache-only accept.
        /// Refusal is an `assert`.
        fn cache_at(
            session: &mut Session,
            index: u32,
            epoch: u32,
            content: u64,
            columns: u32,
            rows: u32,
            samples: &[f32],
        ) {
            let mut bytes = Vec::new();
            for value in samples {
                bytes.extend_from_slice(&value.to_le_bytes());
            }
            let len = u32::try_from(bytes.len()).unwrap_or(0);
            let (address, ticket) = slot(session, len);
            fill(session, address, &bytes);
            let meta = FrameMeta {
                viewport: 7,
                columns,
                rows,
                generation: 0,
            };
            assert_eq!(
                session.cache_frame(ticket, len, meta, index, epoch, content),
                Ok(())
            );
        }

        /// Commit one 512 by 512 frame of one repeated sample.
        fn commit_flat(session: &mut Session, index: u32, epoch: u32, content: u64, sample: f32) {
            commit_at(
                session,
                index,
                epoch,
                content,
                512,
                512,
                &vec![sample; 512 * 512],
            );
        }

        /// Scroll by a command, the way the shell does. An index change
        /// clears the displayed source, which is today's behaviour.
        fn scroll(session: &mut Session, step: i32) {
            let bytes = command_bytes(11, &step.to_le_bytes());
            let len = u32::try_from(bytes.len()).unwrap_or(0);
            let (address, ticket) = slot(session, len);
            fill(session, address, &bytes);
            assert_ne!(session.apply_commands(ticket, len), 0);
        }

        /// Drain the ring the way `drain_events` does, header included.
        fn drain(session: &mut Session) -> Vec<u8> {
            let mut out = vec![0_u8; 16 + 256 * 48];
            let copied = session.copy_ring(&mut out);
            out.truncate(copied);
            out
        }

        /// F-301's cache-only accept for a prefetched frame. With index 0
        /// displayed, a 1 by 1 frame cached at index 1 leaves the displayed
        /// frame, the selection, the generation and the drawn bytes exactly
        /// as they were, is resident under its content, and a resident show
        /// of index 1 then draws its sample. A frame of an older epoch, a
        /// foreign ticket and a wrong length cache nothing.
        #[test]
        fn cache_frame_keeps_a_frame_without_touching_the_display() {
            let keys = [key(1, 1), key(1, 2)];
            let (mut session, epoch) = cached_session(&keys);
            assert_eq!(session.set_frame_budget(1024), 1);
            commit_at(&mut session, 0, epoch, CONTENTS[0], 1, 1, &[40.0]);
            assert!(session.draw_committed_mono().is_ok());
            let drawn = session.presented_frame().to_vec();
            let generation = session.viewport().generation();
            let mut state = [0_u8; super::STATE_BYTES];
            assert_ne!(session.copy_state(&mut state), 0);

            let meta = FrameMeta {
                viewport: 7,
                columns: 1,
                rows: 1,
                generation: 0,
            };
            let bytes = 90.0_f32.to_le_bytes();
            let (address, ticket) = slot(&mut session, 4);
            fill(&mut session, address, &bytes);
            assert_eq!(
                session.cache_frame(ticket, 4, meta, 1, epoch + 1, CONTENTS[1]),
                Err(SessionError::Selection)
            );
            assert!(!session.frame_resident(1, epoch, CONTENTS[1], 1, 1));
            let (address, ticket) = slot(&mut session, 4);
            fill(&mut session, address, &bytes);
            assert_eq!(
                session.cache_frame(ticket + 1, 4, meta, 1, epoch, CONTENTS[1]),
                Err(SessionError::Stale)
            );
            assert_eq!(
                session.cache_frame(ticket, 8, meta, 1, epoch, CONTENTS[1]),
                Err(SessionError::Length)
            );
            assert!(!session.frame_resident(1, epoch, CONTENTS[1], 1, 1));

            let (address, ticket) = slot(&mut session, 4);
            fill(&mut session, address, &bytes);
            assert_eq!(
                session.cache_frame(ticket, 4, meta, 1, epoch, CONTENTS[1]),
                Ok(())
            );
            assert!(session.frame_resident(1, epoch, CONTENTS[1], 1, 1));
            // The display is untouched: samples, generation, state and bytes.
            assert_eq!(session.stored_samples().first().map(|v| v.0), Some(40.0));
            assert_eq!(session.viewport().generation(), generation);
            let mut after = [0_u8; super::STATE_BYTES];
            assert_ne!(session.copy_state(&mut after), 0);
            assert_eq!(after, state);
            assert_eq!(session.presented_frame(), &drawn[..]);

            scroll(&mut session, 1);
            assert_eq!(session.show_resident(1, epoch, CONTENTS[1], 1, 1), Ok(1));
            assert_eq!(session.stored_samples().first().map(|v| v.0), Some(90.0));
        }

        /// The kind of every event in a drained ring. Events start at 16.
        fn kinds(ring: &[u8]) -> Vec<u32> {
            let mut out = Vec::new();
            let mut at = 16;
            while at + 48 <= ring.len() {
                out.push(super::read_u32(ring, at));
                at += 48;
            }
            out
        }

        fn read_u64(bytes: &[u8], at: usize) -> u64 {
            let mut buf = [0_u8; 8];
            let Some(slot_bytes) = bytes.get(at..at + 8) else {
                return u64::MAX;
            };
            buf.copy_from_slice(slot_bytes);
            u64::from_le_bytes(buf)
        }

        /// Cache a full budget of three frames directly on the field. The
        /// budget change itself is not the observation in these fixtures,
        /// and this keeps their rings free of its event.
        fn with_budget(session: &mut Session, budget: usize) {
            session.frames = ImageCache::new(budget);
        }

        /// Whether the held samples equal `values` bit for bit. The
        /// comparison is on the little-endian bytes, never on floats.
        fn samples_are(samples: &[Stored], values: &[f32]) -> bool {
            samples.len() == values.len()
                && samples
                    .iter()
                    .zip(values.iter())
                    .all(|(stored, value)| stored.0.to_le_bytes() == value.to_le_bytes())
        }

        /// The first held sample's bytes, or zeros when there is none.
        fn first_sample(samples: &[Stored]) -> [u8; 4] {
            match samples.first() {
                Some(stored) => stored.0.to_le_bytes(),
                None => [0; 4],
            }
        }

        /// The plan's frame size as the `u64` the payload fields carry.
        fn frame_bytes(times: usize) -> u64 {
            u64::try_from(FRAME_BYTES)
                .unwrap_or(u64::MAX)
                .saturating_mul(u64::try_from(times).unwrap_or(u64::MAX))
        }

        #[test]
        fn four_1mib_commits_report_pressure_then_eviction_in_order() {
            // AC2. Budget 3,145,728 = 3 * 1,048,576. Four commits of 512 by
            // 512 frames: `used` walks 1,048,576, 2,097,152, 3,145,728,
            // 3,145,728. The events are, in order, none, one pressure
            // Elevated, one pressure Critical, then one evicted for index
            // 0's key, and no pressure with the eviction because the band
            // has not moved. Band edges, hand-computed from F-034's integer
            // comparisons: Elevated needs 2 * 2,097,152 = 4,194,304 >=
            // 3,145,728, and 10 * 2,097,152 = 20,971,520 < 28,311,552 = 9 *
            // 3,145,728 keeps it below Critical. The third commit is
            // Critical: 31,457,280 >= 28,311,552.
            let keys: Vec<FrameKey> = (0..4).map(|instance| key(5, instance)).collect();
            let (mut session, epoch) = cached_session(&keys);
            with_budget(&mut session, 3_145_728);

            commit_flat(&mut session, 0, epoch, CONTENTS[0], 10.0);
            assert_eq!(session.frame_cache_pressure().used, FRAME_BYTES);
            assert_eq!(drain(&mut session).len(), 16);

            scroll(&mut session, 1);
            commit_flat(&mut session, 1, epoch, CONTENTS[1], 20.0);
            assert_eq!(session.frame_cache_pressure().used, 2 * FRAME_BYTES);
            let ring = drain(&mut session);
            assert_eq!(kinds(&ring), [KIND_PRESSURE]);
            // The pressure payload: the decoded tier at 0, used at 4, budget
            // at 12, entries at 20, evicted and refused at 24 and 28.
            assert_eq!(super::read_u32(&ring, 16 + 16), 1);
            assert_eq!(read_u64(&ring, 16 + 16 + 4), frame_bytes(2));
            assert_eq!(read_u64(&ring, 16 + 16 + 12), 3_145_728);
            assert_eq!(super::read_u32(&ring, 16 + 16 + 20), 2);

            scroll(&mut session, 1);
            commit_flat(&mut session, 2, epoch, CONTENTS[2], 30.0);
            assert_eq!(session.frame_cache_pressure().used, 3_145_728);
            let ring = drain(&mut session);
            assert_eq!(kinds(&ring), [KIND_PRESSURE]);
            assert_eq!(read_u64(&ring, 16 + 16 + 4), 3_145_728);

            scroll(&mut session, 1);
            commit_flat(&mut session, 3, epoch, CONTENTS[3], 40.0);
            assert_eq!(session.frame_cache_pressure().used, 3_145_728);
            let ring = drain(&mut session);
            // The evicted payload: index 0's key, series 5 at 0, instance at
            // 8, frame at 12 and 1,048,576 bytes at 16.
            assert_eq!(kinds(&ring), [KIND_EVICTED]);
            assert_eq!(read_u64(&ring, 16 + 16), 5);
            assert_eq!(super::read_u32(&ring, 16 + 16 + 8), 0);
            assert_eq!(read_u64(&ring, 16 + 16 + 16), frame_bytes(1));
        }

        #[test]
        fn a_default_budget_caches_nothing_and_leaves_the_ring_to_kind_6() {
            // AC3. No set_frame_budget: the default budget is 0, which is
            // off. A cached commit displays as today, holds nothing and
            // emits nothing, so the next event the ring carries is a
            // presented frame and nothing else.
            let (mut session, epoch) = cached_session(&[key(5, 0), key(5, 1)]);
            commit_flat(&mut session, 0, epoch, CONTENTS[0], 10.0);
            assert_eq!(session.frame_cache_pressure().budget, 0);
            assert_eq!(session.frame_cache_pressure().used, 0);
            assert_eq!(drain(&mut session).len(), 16);
            assert_ne!(session.present(1, 1), u64::MAX);
            assert_eq!(kinds(&drain(&mut session)), [KIND_PRESENTED]);
        }

        #[test]
        fn residency_is_not_a_use() {
            // AC4. 1 for the matching triple, 0 for another content, other
            // columns or other rows, and 0 under a stale epoch. The query
            // moves neither recency nor used, so the next eviction is still
            // index 0's key: a query that marked a use would lift that entry
            // above its neighbours and evict index 1's key instead.
            let keys: Vec<FrameKey> = (0..4).map(|instance| key(5, instance)).collect();
            let (mut session, epoch) = cached_session(&keys);
            with_budget(&mut session, 3_145_728);
            for (index, (content, sample)) in
                CONTENTS.iter().zip([10.0_f32, 20.0, 30.0]).enumerate()
            {
                if index > 0 {
                    scroll(&mut session, 1);
                }
                commit_flat(
                    &mut session,
                    u32::try_from(index).unwrap_or(0),
                    epoch,
                    *content,
                    sample,
                );
            }
            assert_eq!(session.frame_cache_pressure().used, 3_145_728);
            // The three inserts' own events are setup, not the observation.
            drain(&mut session);

            let request = (0_u32, epoch, CONTENTS[0], 512_u32, 512_u32);
            assert!(session.frame_resident(request.0, request.1, request.2, request.3, request.4));
            // Another content, including one that differs only above the
            // 32-bit half.
            assert!(!session.frame_resident(0, epoch, CONTENTS[0] ^ 1, 512, 512));
            assert!(!session.frame_resident(0, epoch, 0x2_0000_0001, 512, 512));
            assert!(!session.frame_resident(0, epoch, CONTENTS[0], 511, 512));
            assert!(!session.frame_resident(0, epoch, CONTENTS[0], 512, 513));
            // The mismatched queries kept the entry.
            assert!(session.frame_resident(0, epoch, CONTENTS[0], 512, 512));
            // A stale epoch and epoch 0 answer 0.
            assert!(!session.frame_resident(0, epoch.wrapping_add(1), CONTENTS[0], 512, 512));
            assert!(!session.frame_resident(0, 0, CONTENTS[0], 512, 512));
            // Nothing about the queries changed the bytes held.
            assert_eq!(session.frame_cache_pressure().used, 3_145_728);

            // The next eviction is still index 0's key.
            scroll(&mut session, 1);
            commit_flat(&mut session, 3, epoch, CONTENTS[3], 40.0);
            let ring = drain(&mut session);
            assert_eq!(kinds(&ring), [KIND_EVICTED]);
            assert_eq!(super::read_u32(&ring, 16 + 16 + 8), 0);
        }

        #[test]
        fn show_resident_displays_and_stale_refuses() {
            // AC5 and D1. One-sample frames of 4 bytes against a 12-byte
            // budget. Index 2 is displayed and selected. A show of index 1
            // while index 2 is selected is the Selection refusal
            // commit_selected_frame gives: nothing is drawn, the loading
            // flag is as the commit left it and the entry stays. Scrolled
            // to index 1, a mismatched show removes the entry, returns 0
            // and draws nothing, and the removal drops used from 12 to 8,
            // which crosses Critical to Elevated: 10 * 8 = 80 < 108 = 9 *
            // 12, so one pressure event follows. A matching show puts
            // index 1's samples in stored_samples and their little-endian
            // bytes in last_frame, clears loading and draws.
            let keys: Vec<FrameKey> = (0..4).map(|instance| key(5, instance)).collect();
            let (mut session, epoch) = cached_session(&keys);
            with_budget(&mut session, 12);
            commit_at(&mut session, 0, epoch, CONTENTS[0], 1, 1, &[10.0]);
            scroll(&mut session, 1);
            commit_at(&mut session, 1, epoch, CONTENTS[1], 1, 1, &[20.0]);
            scroll(&mut session, 1);
            commit_at(&mut session, 2, epoch, CONTENTS[2], 1, 1, &[30.0]);
            assert_eq!(session.frame_cache_pressure().used, 12);
            drain(&mut session);

            // The unselected show. The display is index 2's and stays so,
            // and the entry is kept for the show that follows.
            assert_eq!(
                session.show_resident(1, epoch, CONTENTS[1] ^ 1, 1, 1),
                Err(SessionError::Selection)
            );
            assert!(samples_are(session.stored_samples(), &[30.0]));
            assert_eq!(session.frame_cache_pressure().used, 12);
            assert!(session.frame_resident(1, epoch, CONTENTS[1], 1, 1));
            assert_eq!(drain(&mut session).len(), 16);

            // The selection is index 1 now. The stale show removes the
            // entry and draws nothing.
            scroll(&mut session, -1);
            assert_eq!(
                session.show_resident(1, epoch, CONTENTS[1] ^ 1, 1, 1),
                Ok(0)
            );
            assert!(session.stored_samples().is_empty());
            assert_eq!(session.frame_cache_pressure().used, 8);
            assert_eq!(kinds(&drain(&mut session)), [KIND_PRESSURE]);
            assert!(!session.frame_resident(1, epoch, CONTENTS[1], 1, 1));

            // Put the entry back, so the success path below is the thing
            // that answers both. The selection is already index 1.
            commit_at(&mut session, 1, epoch, CONTENTS[1], 1, 1, &[20.0]);

            assert_eq!(session.show_resident(1, epoch, CONTENTS[1], 1, 1), Ok(1));
            assert!(samples_are(session.stored_samples(), &[20.0]));
            assert_eq!(session.last_frame(), &20.0_f32.to_le_bytes());
            // FLAG_LOADING is bit 2, and the show cleared it.
            assert_eq!(session.viewport().flags() & 2, 0);
            let drawn = session.draw_committed_mono();
            assert!(matches!(drawn, Ok(result) if result.wrote && result.extent == [1, 1]));
            assert_eq!(session.frame_cache_pressure().used, 12);
        }

        #[test]
        fn show_resident_restores_a_fallback_frame_bit_for_bit() {
            // A committed frame whose samples are not all exact unsigned
            // integers takes the `CompactSamples::Full` representation, so
            // the resident hit restores the original bytes and not a `u16`
            // round trip. 0.5 rounds to zero in the biased `f32` shift and
            // -1.0 is outside `0..=65535`, so both force the fallback.
            let keys: Vec<FrameKey> = (0..2).map(|instance| key(5, instance)).collect();
            let (mut session, epoch) = cached_session(&keys);
            with_budget(&mut session, 64);
            let fallback = [0.5_f32, 1.0, 2.0, -1.0];
            commit_at(&mut session, 0, epoch, CONTENTS[0], 2, 2, &fallback);
            assert!(samples_are(session.stored_samples(), &fallback));
            assert!(session.frame_resident(0, epoch, CONTENTS[0], 2, 2));

            // Show another frame, then return to frame 0 through the cache.
            scroll(&mut session, 1);
            commit_at(
                &mut session,
                1,
                epoch,
                CONTENTS[1],
                2,
                2,
                &[10.0, 20.0, 30.0, 40.0],
            );
            assert!(samples_are(
                session.stored_samples(),
                &[10.0, 20.0, 30.0, 40.0]
            ));
            scroll(&mut session, -1);
            assert_eq!(session.show_resident(0, epoch, CONTENTS[0], 2, 2), Ok(1));
            assert!(samples_are(session.stored_samples(), &fallback));
        }

        /// Set D-29's window through command 7, centre `centre`, width
        /// `width`, LINEAR, so the drawn bytes depend on the sample values
        /// and not on the identity chain's threshold at 39.5.
        fn set_window(session: &mut Session, centre: f64, width: f64) {
            let mut payload = Vec::new();
            payload.extend_from_slice(&centre.to_le_bytes());
            payload.extend_from_slice(&width.to_le_bytes());
            payload.push(0);
            let bytes = command_bytes(7, &payload);
            let len = u32::try_from(bytes.len()).unwrap_or(0);
            let (address, ticket) = slot(session, len);
            fill(session, address, &bytes);
            assert_ne!(session.apply_commands(ticket, len), 0);
        }

        /// The resident show draws the same bytes the restore path draws.
        ///
        /// The restore path commits the frame and draws the plane the commit
        /// left in `stored_samples`. The resident path caches the same frame,
        /// shows it from the cache and draws the entry's shared handle. Every
        /// presented byte must match, for a compact u16 frame and a full f32
        /// frame, nearest and linear. A lossy u16 round trip or a stale
        /// handle changes a byte here.
        #[test]
        fn resident_show_draws_the_same_bytes_as_the_restore() {
            let compact: Vec<f32> = [10.0_f32, 50.0, 30.0, 60.0]
                .into_iter()
                .cycle()
                .take(16)
                .collect();
            let full: Vec<f32> = compact.iter().map(|value| value + 0.5).collect();
            let cases: [(&[f32], &str); 2] = [(&compact, "compact"), (&full, "full")];
            for (samples, label) in cases {
                for mode in [0_u32, 1_u32] {
                    let keys = [key(5, 0), key(5, 1)];

                    // The restore path: commit, then draw the committed plane.
                    let (mut restored, epoch) = cached_session(&keys);
                    assert!(restored.bind_cpu(8.0, 8.0, 1.0).is_ok());
                    set_window(&mut restored, 40.0, 400.0);
                    assert!(restored.set_interpolation(mode).is_ok());
                    commit_at(&mut restored, 0, epoch, CONTENTS[0], 4, 4, samples);
                    assert!(restored.draw_settled_committed().is_ok());
                    let expected = restored.presented_frame().to_vec();

                    // The resident path: cache frame 0, display frame 1,
                    // return to frame 0 through the cache and draw it.
                    let (mut resident, epoch) = cached_session(&keys);
                    assert_eq!(resident.set_frame_budget(1024), 1);
                    assert!(resident.bind_cpu(8.0, 8.0, 1.0).is_ok());
                    set_window(&mut resident, 40.0, 400.0);
                    assert!(resident.set_interpolation(mode).is_ok());
                    commit_at(&mut resident, 0, epoch, CONTENTS[0], 4, 4, samples);
                    scroll(&mut resident, 1);
                    commit_at(&mut resident, 1, epoch, CONTENTS[1], 4, 4, samples);
                    scroll(&mut resident, -1);
                    assert_eq!(
                        resident.show_resident(0, epoch, CONTENTS[0], 4, 4),
                        Ok(1),
                        "{label} mode {mode}"
                    );
                    assert!(resident.draw_settled_committed().is_ok());
                    assert_eq!(
                        resident.presented_frame(),
                        &expected[..],
                        "{label} mode {mode}"
                    );
                }
            }

            // The interleaved RGB route reads `Stored` samples, so a compact
            // resident frame is materialized once before it draws. The bytes
            // must still match the committed plane's draw exactly.
            let rgb: Vec<f32> = [10.0_f32, 20.0, 30.0, 40.0, 50.0, 60.0].to_vec();
            let keys = [key(5, 0), key(5, 1)];

            let (mut restored, epoch) = cached_session(&keys);
            assert!(restored.bind_cpu(2.0, 1.0, 1.0).is_ok());
            commit_at(&mut restored, 0, epoch, CONTENTS[0], 2, 1, &rgb);
            assert!(restored.select_supported_color(1).is_ok());
            assert!(restored.draw_committed_rgb().is_ok());
            let expected = restored.presented_frame().to_vec();

            let (mut resident, epoch) = cached_session(&keys);
            assert_eq!(resident.set_frame_budget(1024), 1);
            assert!(resident.bind_cpu(2.0, 1.0, 1.0).is_ok());
            commit_at(&mut resident, 0, epoch, CONTENTS[0], 2, 1, &rgb);
            scroll(&mut resident, 1);
            commit_at(&mut resident, 1, epoch, CONTENTS[1], 2, 1, &rgb);
            scroll(&mut resident, -1);
            assert_eq!(resident.show_resident(0, epoch, CONTENTS[0], 2, 1), Ok(1));
            assert!(resident.select_supported_color(1).is_ok());
            assert!(resident.draw_committed_rgb().is_ok());
            assert_eq!(resident.presented_frame(), &expected[..], "rgb");
        }

        /// A shown frame owns its samples across every cache change.
        ///
        /// The shown frame's samples are held by the cache entry's shared
        /// handle, so evicting the entry, or replacing it under the same key
        /// with other bytes, must not change the pixels the next draw writes.
        /// A handle that pointed into the cache instead of owning its samples
        /// would draw the replacement here. A commit replaces the displayed
        /// frame, so the pixels change when one lands: a session that kept the
        /// resident handle across a commit would draw the old frame.
        #[test]
        fn a_shown_frame_owns_its_samples_across_cache_changes() {
            let keys = [key(5, 0), key(5, 1)];
            let (mut session, epoch) = cached_session(&keys);
            assert_eq!(session.set_frame_budget(256), 1);
            assert!(session.bind_cpu(4.0, 4.0, 1.0).is_ok());
            set_window(&mut session, 40.0, 400.0);
            commit_at(&mut session, 0, epoch, CONTENTS[0], 4, 4, &[10.0; 16]);
            scroll(&mut session, 1);
            commit_at(&mut session, 1, epoch, CONTENTS[1], 4, 4, &[80.0; 16]);
            scroll(&mut session, -1);
            assert_eq!(session.show_resident(0, epoch, CONTENTS[0], 4, 4), Ok(1));
            assert!(session.draw_settled_committed().is_ok());
            let shown = session.presented_frame().to_vec();
            assert_eq!(shown.len(), 64);
            assert!(samples_are(session.stored_samples(), &[10.0; 16]));

            // Evict the entry. The displayed frame is outside the cache.
            assert_eq!(session.release_frame(5, 0, 0), 1);
            assert!(!session.frame_resident(0, epoch, CONTENTS[0], 4, 4));
            assert!(session.draw_settled_committed().is_ok());
            assert_eq!(
                session.presented_frame(),
                &shown[..],
                "an eviction changed the drawn pixels"
            );

            // Replace the key with other bytes and another content id. The
            // displayed frame is still the one that was shown.
            let bytes: Vec<u8> = [90.0_f32; 16]
                .iter()
                .flat_map(|value| value.to_le_bytes())
                .collect();
            let len = u32::try_from(bytes.len()).unwrap_or(0);
            let (address, ticket) = slot(&mut session, len);
            fill(&mut session, address, &bytes);
            let meta = FrameMeta {
                viewport: 7,
                columns: 4,
                rows: 4,
                generation: 0,
            };
            assert_eq!(
                session.cache_frame(ticket, len, meta, 0, epoch, CONTENTS[2]),
                Ok(())
            );
            assert!(session.frame_resident(0, epoch, CONTENTS[2], 4, 4));
            assert!(session.draw_settled_committed().is_ok());
            assert_eq!(
                session.presented_frame(),
                &shown[..],
                "a replacement changed the drawn pixels"
            );

            // A commit replaces the displayed frame, so the handle goes and
            // the committed plane is drawn.
            commit_at(&mut session, 0, epoch, CONTENTS[3], 4, 4, &[200.0; 16]);
            assert!(session.draw_settled_committed().is_ok());
            assert_ne!(
                session.presented_frame(),
                &shown[..],
                "a commit left the resident handle in place"
            );
        }

        /// A colour cine reuses one materialized plane across shows and
        /// draws.
        ///
        /// The interleaved RGB route reads `Stored` samples, so a compact
        /// resident frame is materialized into `stored_samples`. A show
        /// moves that plane into the spare buffer instead of dropping it, so
        /// ten shows and draws of the same size restore into the same
        /// allocation: the address and the capacity never move. The draw
        /// after the first show is the one allocation, and every later frame
        /// of the same size reuses it. A show that dropped the plane would
        /// allocate a fresh one per frame, which is the regression this
        /// pins.
        #[test]
        fn a_colour_cine_reuses_one_plane_across_shows_and_draws() {
            let keys = [key(5, 0), key(5, 1)];
            let (mut session, epoch) = cached_session(&keys);
            assert_eq!(session.set_frame_budget(4096), 1);
            assert!(session.bind_cpu(2.0, 2.0, 1.0).is_ok());
            let rgb: Vec<f32> = (0..12)
                .map(|index| f32::from(u16::try_from(index).unwrap_or(0)))
                .collect();
            commit_at(&mut session, 0, epoch, CONTENTS[0], 2, 2, &rgb);
            assert!(session.select_supported_color(1).is_ok());
            assert!(session.draw_committed_rgb().is_ok());
            scroll(&mut session, 1);
            commit_at(&mut session, 1, epoch, CONTENTS[1], 2, 2, &rgb);
            assert!(session.draw_committed_rgb().is_ok());
            scroll(&mut session, -1);

            let mut first = None;
            for round in 0..10 {
                assert_eq!(
                    session.show_resident(0, epoch, CONTENTS[0], 2, 2),
                    Ok(1),
                    "round {round}"
                );
                // The plane the previous draw materialized survived the
                // show in the spare buffer.
                assert_eq!(
                    session.spare_plane_capacity(),
                    12,
                    "round {round}: the show kept the plane's capacity"
                );
                assert!(
                    session.draw_settled_committed().is_ok(),
                    "round {round}: the colour draw"
                );
                let buffer = session
                    .stored_plane_buffer()
                    .unwrap_or_else(|| unreachable!("the colour draw materialized the plane"));
                match first {
                    None => first = Some(buffer),
                    Some(first_buffer) => assert_eq!(buffer, first_buffer, "round {round}"),
                }
            }
        }

        /// A clear after a resident show drops the shown frame's handle.
        ///
        /// The show leaves the samples in the cache's shared handle and
        /// materializes no plane, so the clear must drop that handle too. A
        /// handle left behind would answer `stored_samples` and `last_frame`
        /// with the cleared frame and keep its samples alive outside the
        /// budget.
        #[test]
        fn a_clear_after_a_resident_show_answers_no_samples() {
            let keys = [key(5, 0), key(5, 1)];
            let (mut session, epoch) = cached_session(&keys);
            assert_eq!(session.set_frame_budget(4096), 1);
            assert!(session.bind_cpu(2.0, 2.0, 1.0).is_ok());
            let mono = [1.0_f32, 2.0, 3.0, 4.0];
            commit_at(&mut session, 0, epoch, CONTENTS[0], 2, 2, &mono);
            scroll(&mut session, 1);
            commit_at(&mut session, 1, epoch, CONTENTS[1], 2, 2, &mono);
            scroll(&mut session, -1);
            assert_eq!(session.show_resident(0, epoch, CONTENTS[0], 2, 2), Ok(1));
            session.clear_cpu_source();
            assert!(session.last_meta().is_none());
            assert!(
                session.stored_samples().is_empty(),
                "the shown handle survived the clear"
            );
            assert!(session.last_frame().is_empty());
        }

        /// An interaction draw of a compact colour frame reuses the spare.
        ///
        /// The interaction path checks the frame's layout before it draws.
        /// That check reads the sample count, so it must not materialise a
        /// fresh plane through a shared borrow, which would leave the spare
        /// untouched and allocate one plane per new frame dragged during a
        /// colour cine. The draw takes the spare instead, so it is empty
        /// after the draw.
        #[test]
        fn a_colour_interaction_draw_of_a_compact_frame_takes_the_spare() {
            let keys = [key(5, 0), key(5, 1)];
            let (mut session, epoch) = cached_session(&keys);
            assert_eq!(session.set_frame_budget(4096), 1);
            assert!(session.bind_cpu(2.0, 2.0, 1.0).is_ok());
            let rgb: Vec<f32> = (0..12)
                .map(|index| f32::from(u16::try_from(index).unwrap_or(0)))
                .collect();
            commit_at(&mut session, 0, epoch, CONTENTS[0], 2, 2, &rgb);
            assert!(session.select_supported_color(1).is_ok());
            assert!(session.draw_committed_rgb().is_ok());
            scroll(&mut session, 1);
            commit_at(&mut session, 1, epoch, CONTENTS[1], 2, 2, &rgb);
            assert!(session.draw_committed_rgb().is_ok());
            scroll(&mut session, -1);
            assert_eq!(session.show_resident(0, epoch, CONTENTS[0], 2, 2), Ok(1));
            assert_eq!(
                session.spare_plane_capacity(),
                12,
                "the show kept the plane"
            );
            assert!(
                session.draw_interaction().is_ok(),
                "the colour interaction draw"
            );
            assert_eq!(
                session.spare_plane_capacity(),
                0,
                "the interaction draw took the spare instead of allocating"
            );
        }

        /// The resident show and the draw that follows, timed natively.
        ///
        /// Ignored by default. Run in release with
        /// `cargo test --release -p ocelli-wasm --lib -- --ignored
        /// --nocapture resident_show_timing`. Each round scrolls to the
        /// other frame, shows it and settles the draw, the sequence the cine
        /// loop runs, and the three medians are the show, the draw and the
        /// two together. The compact arm commits 512 by 512 frames whose
        /// samples are exact unsigned integers, so the cache holds the
        /// `CompactSamples::U16` form the cine path meets. The fallback arm
        /// commits fractional samples, so the cache holds the f32 form and
        /// the show has no compact handle to read.
        #[test]
        #[ignore]
        fn resident_show_timing() {
            use std::time::Instant;

            const SIDE: u32 = 512;
            const FRAMES: u32 = 2;
            const ROUNDS: usize = 200;

            fn content_at(index: u32) -> u64 {
                CONTENTS
                    .get(usize::try_from(index).unwrap_or(0))
                    .copied()
                    .unwrap_or(0)
            }

            // Scroll, show and draw one round, returning the show, the draw
            // and the two together in nanoseconds.
            fn rounds(samples: &[f32], side: u32) -> (u128, u128, u128) {
                let keys: Vec<FrameKey> = (0..FRAMES).map(|instance| key(5, instance)).collect();
                let (mut session, epoch) = cached_session(&keys);
                assert_eq!(session.set_frame_budget(16 * 1024 * 1024), 1);
                assert!(
                    session
                        .bind_cpu(f64::from(side), f64::from(side), 1.0)
                        .is_ok()
                );
                commit_at(&mut session, 0, epoch, CONTENTS[0], side, side, samples);
                scroll(&mut session, 1);
                commit_at(&mut session, 1, epoch, CONTENTS[1], side, side, samples);
                let mut shown = Vec::with_capacity(ROUNDS);
                let mut drawn = Vec::with_capacity(ROUNDS);
                let mut together = Vec::with_capacity(ROUNDS);
                let mut current = 1_u32;
                for _ in 0..ROUNDS {
                    let next = if current == 0 { 1 } else { 0 };
                    scroll(&mut session, if next == 1 { 1 } else { -1 });
                    let content = content_at(next);
                    let start = Instant::now();
                    assert_eq!(
                        session.show_resident(next, epoch, content, side, side),
                        Ok(1)
                    );
                    let after_show = Instant::now();
                    assert!(session.draw_settled_committed().is_ok());
                    let after_draw = Instant::now();
                    shown.push(after_show.duration_since(start).as_nanos());
                    drawn.push(after_show.elapsed().as_nanos());
                    together.push(after_draw.duration_since(start).as_nanos());
                    current = next;
                }
                let median = |values: &mut Vec<u128>| -> u128 {
                    values.sort_unstable();
                    values.get(ROUNDS / 2).copied().unwrap_or(0)
                };
                (
                    median(&mut shown),
                    median(&mut drawn),
                    median(&mut together),
                )
            }

            let pixels = usize::try_from(SIDE).unwrap_or(0) * usize::try_from(SIDE).unwrap_or(0);
            let compact: Vec<f32> = (0..pixels)
                .map(|index| f32::from(u16::try_from(index % 4096).unwrap_or(0)))
                .collect();
            let fallback: Vec<f32> = compact.iter().map(|value| value + 0.5).collect();

            let (compact_show, compact_draw, compact_both) = rounds(&compact, SIDE);
            let (fallback_show, fallback_draw, fallback_both) = rounds(&fallback, SIDE);
            println!(
                "compact u16: show {compact_show} ns, draw {compact_draw} ns, both {compact_both} ns"
            );
            println!(
                "f32 fallback: show {fallback_show} ns, draw {fallback_draw} ns, both {fallback_both} ns"
            );
        }

        #[test]
        fn show_resident_refuses_an_index_that_is_not_the_selection() {
            // D1's reproduction from the review. Slice 1 is cached and the
            // selection is slice 0 after the scroll back. A show of slice 1
            // is the Selection refusal, draws nothing and leaves the
            // loading flag as the scroll left it. The code before the fix
            // returned 1 here, adopted slice 1's samples and cleared the
            // loading flag while copy_state still reported slice 0.
            let (mut session, epoch) = cached_session(&[key(5, 0), key(5, 1)]);
            with_budget(&mut session, 8);
            commit_at(&mut session, 0, epoch, CONTENTS[0], 1, 1, &[10.0]);
            scroll(&mut session, 1);
            commit_at(&mut session, 1, epoch, CONTENTS[1], 1, 1, &[20.0]);
            scroll(&mut session, -1);
            drain(&mut session);
            assert_eq!(session.viewport().scroll().index(), Some(0));
            assert_eq!(
                session.show_resident(1, epoch, CONTENTS[1], 1, 1),
                Err(SessionError::Selection)
            );
            assert!(session.stored_samples().is_empty());
            // FLAG_LOADING is bit 2, and the scroll left it set.
            assert_eq!(session.viewport().flags() & 2, 2);
            assert!(session.frame_resident(1, epoch, CONTENTS[1], 1, 1));
            assert_eq!(drain(&mut session).len(), 16);
        }

        #[test]
        fn a_stack_change_keeps_the_cache_and_the_epoch_gates_it() {
            // AC6. configure_stack with the same keys keeps the cache: the
            // display is cleared and residency under the new epoch is 1,
            // under the old epoch 0, and the kept frame still shows.
            let keys = [key(5, 0), key(5, 1)];
            let (mut session, epoch) = cached_session(&keys);
            with_budget(&mut session, 8);
            commit_at(&mut session, 0, epoch, CONTENTS[0], 1, 1, &[10.0]);
            assert!(session.frame_resident(0, epoch, CONTENTS[0], 1, 1));

            let next = install_stack(&mut session, &keys);
            assert_ne!(epoch, next);
            assert!(session.stored_samples().is_empty());
            assert!(session.frame_resident(0, next, CONTENTS[0], 1, 1));
            assert!(!session.frame_resident(0, epoch, CONTENTS[0], 1, 1));
            assert_eq!(session.show_resident(0, next, CONTENTS[0], 1, 1), Ok(1));
            assert!(samples_are(session.stored_samples(), &[10.0]));
        }

        #[test]
        fn release_series_reports_one_event_and_keeps_the_display() {
            // AC7. Budget 4,194,304 holds three 1,048,576-byte frames of
            // series 5 and one of series 6, so used reads 4,194,304 and the
            // band is Critical: 41,943,040 >= 37,748,736. release_series(5)
            // returns 3, used drops to 1,048,576, and the ring holds one
            // released event with frames 3 and bytes 3,145,728, then one
            // pressure Low, because 2,097,152 < 4,194,304. The displayed
            // frame is outside the cache and stays.
            let keys = [key(5, 0), key(5, 1), key(5, 2), key(6, 3)];
            let (mut session, epoch) = cached_session(&keys);
            with_budget(&mut session, 4_194_304);
            for (index, (content, sample)) in CONTENTS
                .iter()
                .zip([10.0_f32, 20.0, 30.0, 40.0])
                .enumerate()
            {
                if index > 0 {
                    scroll(&mut session, 1);
                }
                commit_flat(
                    &mut session,
                    u32::try_from(index).unwrap_or(0),
                    epoch,
                    *content,
                    sample,
                );
            }
            assert_eq!(session.frame_cache_pressure().used, 4_194_304);
            drain(&mut session);
            assert_eq!(
                first_sample(session.stored_samples()),
                40.0_f32.to_le_bytes()
            );

            assert_eq!(session.release_series(5), 3);
            assert_eq!(session.frame_cache_pressure().used, FRAME_BYTES);
            assert_eq!(
                first_sample(session.stored_samples()),
                40.0_f32.to_le_bytes()
            );
            let ring = drain(&mut session);
            assert_eq!(kinds(&ring), [KIND_RELEASED, KIND_PRESSURE]);
            // The released payload: series at 0, frames at 8, bytes at 16.
            assert_eq!(read_u64(&ring, 16 + 16), 5);
            assert_eq!(super::read_u32(&ring, 16 + 16 + 8), 3);
            assert_eq!(read_u64(&ring, 16 + 16 + 16), frame_bytes(3));
            // The pressure reading is Low: 1,048,576 of 4,194,304.
            let second = 16 + 48;
            assert_eq!(super::read_u32(&ring, second + 16), 1);
            assert_eq!(read_u64(&ring, second + 16 + 4), frame_bytes(1));
            assert_eq!(read_u64(&ring, second + 16 + 12), 4_194_304);
        }

        #[test]
        fn release_frame_releases_one_key_and_reports_only_a_band_crossing() {
            // F-302 AC1 and AC3. Budget 4,194,304 holds three 1,048,576-byte
            // frames of series 5, instances 0 to 2, so used reads 3,145,728
            // and the band is Elevated: 2 * 3,145,728 = 6,291,456 >=
            // 4,194,304, and 10 * 3,145,728 = 31,457,280 < 9 * 4,194,304 =
            // 37,748,736. release_frame(5, 1, 0) returns 1 and used drops by
            // exactly 1,048,576 to 2,097,152, still Elevated because 2 *
            // 2,097,152 = 4,194,304 >= 4,194,304, so the ring stays empty.
            // A second call returns 0. Releasing instance 0 then drops used
            // to 1,048,576, which is Low because 2,097,152 < 4,194,304, so
            // exactly one pressure reading follows and no released event.
            let keys = [key(5, 0), key(5, 1), key(5, 2)];
            let (mut session, epoch) = cached_session(&keys);
            with_budget(&mut session, 4_194_304);
            for (index, (content, sample)) in
                CONTENTS.iter().zip([10.0_f32, 20.0, 30.0]).enumerate()
            {
                if index > 0 {
                    scroll(&mut session, 1);
                }
                commit_flat(
                    &mut session,
                    u32::try_from(index).unwrap_or(0),
                    epoch,
                    *content,
                    sample,
                );
            }
            assert_eq!(session.frame_cache_pressure().used, 3_145_728);
            drain(&mut session);

            // Each argument names the key: another series or another frame
            // of the same instance is not held.
            assert_eq!(session.release_frame(6, 1, 0), 0);
            assert_eq!(session.release_frame(5, 1, 1), 0);
            assert_eq!(session.frame_cache_pressure().used, 3_145_728);

            assert_eq!(session.release_frame(5, 1, 0), 1);
            assert_eq!(session.frame_cache_pressure().used, 2_097_152);
            assert!(session.frame_resident(0, epoch, CONTENTS[0], 512, 512));
            assert!(!session.frame_resident(1, epoch, CONTENTS[1], 512, 512));
            assert!(session.frame_resident(2, epoch, CONTENTS[2], 512, 512));
            assert_eq!(drain(&mut session).len(), 16);

            assert_eq!(session.release_frame(5, 1, 0), 0);
            assert_eq!(session.frame_cache_pressure().used, 2_097_152);
            assert!(session.frame_resident(0, epoch, CONTENTS[0], 512, 512));
            assert!(session.frame_resident(2, epoch, CONTENTS[2], 512, 512));
            assert_eq!(drain(&mut session).len(), 16);

            assert_eq!(session.release_frame(5, 0, 0), 1);
            assert_eq!(session.frame_cache_pressure().used, FRAME_BYTES);
            let ring = drain(&mut session);
            assert_eq!(kinds(&ring), [KIND_PRESSURE]);
            // The pressure reading: used at 4 and budget at 12.
            assert_eq!(read_u64(&ring, 16 + 16 + 4), frame_bytes(1));
            assert_eq!(read_u64(&ring, 16 + 16 + 12), 4_194_304);
        }

        #[test]
        fn release_frame_of_the_displayed_frame_keeps_the_committed_samples() {
            // F-302 AC2. The displayed frame's cache entry is released, the
            // committed samples stay, and a resize to a new extent draws the
            // same bytes as a control session that released nothing. A
            // release that cleared the committed frame would refuse the draw.
            let keys = [key(5, 0)];
            let (mut released, epoch) = cached_session(&keys);
            let (mut control, control_epoch) = cached_session(&keys);
            for (session, stack_epoch) in [(&mut released, epoch), (&mut control, control_epoch)] {
                with_budget(session, 4_194_304);
                commit_flat(session, 0, stack_epoch, CONTENTS[0], 10.0);
            }

            assert_eq!(released.release_frame(5, 0, 0), 1);
            assert_eq!(released.frame_cache_pressure().used, 0);
            assert!(!released.frame_resident(0, epoch, CONTENTS[0], 512, 512));
            assert!(samples_are(
                released.stored_samples(),
                &vec![10.0; 512 * 512]
            ));
            assert!(samples_are(
                control.stored_samples(),
                &vec![10.0; 512 * 512]
            ));

            assert_eq!(released.resize_cpu(2.0, 2.0, 1.0), Ok([2, 2]));
            assert_eq!(control.resize_cpu(2.0, 2.0, 1.0), Ok([2, 2]));
            let drawn = released.draw_committed_mono();
            let reference = control.draw_committed_mono();
            assert!(drawn.is_ok_and(|result| result.wrote && result.extent == [2, 2]));
            assert!(reference.is_ok_and(|result| result.wrote));
            assert_eq!(released.cpu_frame().len(), 2 * 2 * 4);
            assert_eq!(released.cpu_frame(), control.cpu_frame());
        }

        #[test]
        fn a_shrunk_budget_evicts_then_reports_the_budget_change() {
            // AC8. set_frame_budget(1,048,576) with three frames cached
            // evicts the two least recently used, then reports one
            // budgetChanged with budget 1,048,576, evicted 2 and evicted
            // bytes 2,097,152. The band was Critical at 3,145,728 used and
            // is Critical again at 1,048,576 of 1,048,576, because 10 *
            // 1,048,576 >= 9 * 1,048,576 either way, so no pressure event
            // follows. BudgetChanged before the evictions would be against
            // F-034's order and would go red here.
            let keys: Vec<FrameKey> = (0..3).map(|instance| key(5, instance)).collect();
            let (mut session, epoch) = cached_session(&keys);
            with_budget(&mut session, 3_145_728);
            for (index, (content, sample)) in
                CONTENTS.iter().zip([10.0_f32, 20.0, 30.0]).enumerate()
            {
                if index > 0 {
                    scroll(&mut session, 1);
                }
                commit_flat(
                    &mut session,
                    u32::try_from(index).unwrap_or(0),
                    epoch,
                    *content,
                    sample,
                );
            }
            drain(&mut session);

            assert_eq!(
                session.set_frame_budget(u32::try_from(FRAME_BYTES).unwrap_or(0)),
                1
            );
            let ring = drain(&mut session);
            assert_eq!(
                kinds(&ring),
                [KIND_EVICTED, KIND_EVICTED, KIND_BUDGET_CHANGED]
            );
            // The evictions are least recently used first: index 0's key,
            // then index 1's, each at 1,048,576 bytes.
            assert_eq!(super::read_u32(&ring, 16 + 16 + 8), 0);
            assert_eq!(read_u64(&ring, 16 + 16 + 16), frame_bytes(1));
            let second = 16 + 48;
            assert_eq!(super::read_u32(&ring, second + 16 + 8), 1);
            assert_eq!(read_u64(&ring, second + 16 + 16), frame_bytes(1));
            // The budget change: the decoded tier at 0, budget at 4, evicted
            // bytes at 12, evicted entries at 20 and dropped at 24.
            let third = 16 + 2 * 48;
            assert_eq!(super::read_u32(&ring, third + 16), 1);
            assert_eq!(read_u64(&ring, third + 16 + 4), frame_bytes(1));
            assert_eq!(read_u64(&ring, third + 16 + 12), frame_bytes(2));
            assert_eq!(super::read_u32(&ring, third + 16 + 20), 2);
            assert_eq!(session.frame_cache_pressure().used, FRAME_BYTES);
            // And no pressure event: the band did not cross.
            assert_eq!(drain(&mut session).len(), 16);
        }

        #[test]
        fn a_budget_change_that_crosses_a_band_reports_the_pressure_last() {
            // S1. Two 1,048,576-byte frames of a 2,097,152-byte budget are
            // Critical: 10 * 2,097,152 >= 9 * 2,097,152. set_frame_budget(0)
            // evicts both, least recently used first, then one
            // BudgetChanged, then the pressure the crossing to Low pushes,
            // because 0 of 0 is Low. Removing the trailing band call after
            // the budget change leaves this list at three events and goes
            // red here.
            let keys: Vec<FrameKey> = (0..2).map(|instance| key(5, instance)).collect();
            let (mut session, epoch) = cached_session(&keys);
            with_budget(&mut session, 2_097_152);
            commit_flat(&mut session, 0, epoch, CONTENTS[0], 10.0);
            scroll(&mut session, 1);
            commit_flat(&mut session, 1, epoch, CONTENTS[1], 20.0);
            drain(&mut session);

            assert_eq!(session.set_frame_budget(0), 1);
            let ring = drain(&mut session);
            assert_eq!(
                kinds(&ring),
                [
                    KIND_EVICTED,
                    KIND_EVICTED,
                    KIND_BUDGET_CHANGED,
                    KIND_PRESSURE
                ]
            );
            // The evictions are least recently used first: index 0's key,
            // then index 1's, each at 1,048,576 bytes.
            assert_eq!(super::read_u32(&ring, 16 + 16 + 8), 0);
            assert_eq!(read_u64(&ring, 16 + 16 + 16), frame_bytes(1));
            let second = 16 + 48;
            assert_eq!(super::read_u32(&ring, second + 16 + 8), 1);
            assert_eq!(read_u64(&ring, second + 16 + 16), frame_bytes(1));
            // The budget change: the decoded tier at 0, budget 0 at 4,
            // evicted bytes at 12 and evicted entries at 20.
            let third = 16 + 2 * 48;
            assert_eq!(super::read_u32(&ring, third + 16), 1);
            assert_eq!(read_u64(&ring, third + 16 + 4), 0);
            assert_eq!(read_u64(&ring, third + 16 + 12), frame_bytes(2));
            assert_eq!(super::read_u32(&ring, third + 16 + 20), 2);
            // The pressure reading the crossing pushed: used 0 of 0, and
            // the two evictions this change returned are its counts.
            let fourth = 16 + 3 * 48;
            assert_eq!(super::read_u32(&ring, fourth + 16), 1);
            assert_eq!(read_u64(&ring, fourth + 16 + 4), 0);
            assert_eq!(read_u64(&ring, fourth + 16 + 12), 0);
            assert_eq!(super::read_u32(&ring, fourth + 16 + 24), 2);
            assert_eq!(session.frame_cache_pressure().used, 0);
        }

        #[test]
        fn a_shape_refusal_and_a_contentless_commit_are_not_cached() {
            // F-279 refuses a partial f32 payload before it becomes a
            // displayed or cached frame. A valid contentless selected commit
            // still displays without caching. Neither emits a cache event.
            let (mut session, epoch) = cached_session(&[key(5, 0)]);
            with_budget(&mut session, 64);
            let meta = FrameMeta {
                viewport: 7,
                columns: 1,
                rows: 1,
                generation: 0,
            };
            let (address, ticket) = slot(&mut session, 3);
            fill(&mut session, address, &[1, 2, 3]);
            assert_eq!(
                session.commit_cached_frame(ticket, 3, meta, 0, epoch, CONTENTS[0]),
                Err(SessionError::Shape)
            );
            assert!(session.stored_samples().is_empty());
            assert!(session.last_frame().is_empty());
            assert_eq!(session.last_meta(), None);
            assert_eq!(session.bulk_ticket(), 0);
            assert_eq!(session.frame_cache_pressure().used, 0);
            assert_eq!(drain(&mut session).len(), 16);

            let (address, ticket) = slot(&mut session, 4);
            fill(&mut session, address, &40_f32.to_le_bytes());
            assert_eq!(
                session.commit_selected_frame(ticket, 4, meta, 0, epoch),
                Ok(())
            );
            assert!(samples_are(session.stored_samples(), &[40.0]));
            assert_eq!(session.frame_cache_pressure().used, 0);
            assert_eq!(drain(&mut session).len(), 16);
        }

        #[test]
        fn a_frame_larger_than_the_whole_budget_is_refused_and_displayed() {
            // AC10. A budget of 4 bytes holds one one-sample frame. A
            // two-sample frame is 8 bytes: refused with one cache.refused
            // naming index 1's key and 8 bytes, never admitted against D-24,
            // and displayed as today with used unchanged at 4.
            let (mut session, epoch) = cached_session(&[key(5, 0), key(5, 1)]);
            with_budget(&mut session, 4);
            commit_at(&mut session, 0, epoch, CONTENTS[0], 1, 1, &[10.0]);
            assert_eq!(session.frame_cache_pressure().used, 4);
            drain(&mut session);

            scroll(&mut session, 1);
            commit_at(&mut session, 1, epoch, CONTENTS[1], 2, 1, &[10.0, 20.0]);
            assert!(samples_are(session.stored_samples(), &[10.0, 20.0]));
            assert_eq!(session.frame_cache_pressure().used, 4);
            let ring = drain(&mut session);
            assert_eq!(kinds(&ring), [KIND_REFUSED]);
            assert_eq!(super::read_u32(&ring, 16 + 16 + 8), 1);
            assert_eq!(read_u64(&ring, 16 + 16 + 16), 8);

            // D3. The refusal is counted for the next reading: refused 1 at
            // payload offset 28, and no eviction at 24, because the insert
            // was refused before anything left. Before the fix the reading
            // reported constant zeros.
            assert_eq!(session.request_frame_pressure(), 1);
            let ring = drain(&mut session);
            assert_eq!(kinds(&ring), [KIND_PRESSURE]);
            assert_eq!(super::read_u32(&ring, 16 + 16 + 24), 0);
            assert_eq!(super::read_u32(&ring, 16 + 16 + 28), 1);
        }

        #[test]
        fn a_pressure_reading_carries_the_counts_since_the_previous_one() {
            // D3. AC2's walk: budget 3,145,728 and four 512 by 512 commits.
            // The second and the third commit push the Elevated and the
            // Critical crossing readings, and the fourth evicts index 0's
            // entry with no crossing of its own. A requested reading then
            // reports evicted 1 at payload offset 24, and a second reading
            // reports 0: the counts are F-034's TierCounters, taken at each
            // pressure push. Before the fix both readings reported
            // constant zeros.
            let keys: Vec<FrameKey> = (0..4).map(|instance| key(5, instance)).collect();
            let (mut session, epoch) = cached_session(&keys);
            with_budget(&mut session, 3_145_728);
            for (index, (content, sample)) in CONTENTS
                .iter()
                .zip([10.0_f32, 20.0, 30.0, 40.0])
                .enumerate()
            {
                if index > 0 {
                    scroll(&mut session, 1);
                }
                commit_flat(
                    &mut session,
                    u32::try_from(index).unwrap_or(0),
                    epoch,
                    *content,
                    sample,
                );
            }
            let ring = drain(&mut session);
            assert_eq!(kinds(&ring), [KIND_PRESSURE, KIND_PRESSURE, KIND_EVICTED]);

            assert_eq!(session.request_frame_pressure(), 1);
            let ring = drain(&mut session);
            assert_eq!(kinds(&ring), [KIND_PRESSURE]);
            assert_eq!(super::read_u32(&ring, 16 + 16 + 24), 1);
            assert_eq!(super::read_u32(&ring, 16 + 16 + 28), 0);

            assert_eq!(session.request_frame_pressure(), 1);
            let ring = drain(&mut session);
            assert_eq!(kinds(&ring), [KIND_PRESSURE]);
            assert_eq!(super::read_u32(&ring, 16 + 16 + 24), 0);
            assert_eq!(super::read_u32(&ring, 16 + 16 + 28), 0);
        }

        #[test]
        fn displaced_and_released_frames_are_not_counted_as_evictions() {
            // S1. The review's zz_probe_d3 walk on 4-byte frames against an
            // 8-byte budget: the evicting commit's reading reports evicted 1
            // at payload offset 24, a repeat commit of the same content
            // displaces and the next reading reports 0, a stale removal
            // pushes a crossing reading with 0, and the release pushes one
            // with 0 too. Counting a Displaced event as an eviction in
            // note_counters goes red here. release_series does not call
            // note_counters, so the release half goes red only when a
            // release both reaches note_counters and is counted there.
            let keys: Vec<FrameKey> = (0..3).map(|instance| key(5, instance)).collect();
            let (mut session, epoch) = cached_session(&keys);
            with_budget(&mut session, 8);
            for (index, (content, sample)) in
                CONTENTS.iter().zip([10.0_f32, 20.0, 30.0]).enumerate()
            {
                if index > 0 {
                    scroll(&mut session, 1);
                }
                commit_at(
                    &mut session,
                    u32::try_from(index).unwrap_or(0),
                    epoch,
                    *content,
                    1,
                    1,
                    &[sample],
                );
            }
            assert_eq!(session.frame_cache_pressure().used, 8);
            // The walk itself: two band crossings and index 0's eviction.
            assert_eq!(
                kinds(&drain(&mut session)),
                [KIND_PRESSURE, KIND_PRESSURE, KIND_EVICTED]
            );

            // The evicting commit's reading reports it at payload offset 24.
            assert_eq!(session.request_frame_pressure(), 1);
            let ring = drain(&mut session);
            assert_eq!(kinds(&ring), [KIND_PRESSURE]);
            assert_eq!(super::read_u32(&ring, 16 + 16 + 24), 1);
            assert_eq!(super::read_u32(&ring, 16 + 16 + 28), 0);

            // The reading resets, so the next one starts from zero.
            assert_eq!(session.request_frame_pressure(), 1);
            let ring = drain(&mut session);
            assert_eq!(kinds(&ring), [KIND_PRESSURE]);
            assert_eq!(super::read_u32(&ring, 16 + 16 + 24), 0);
            assert_eq!(super::read_u32(&ring, 16 + 16 + 28), 0);

            // A repeat commit of the same content at the resident index 1
            // displaces and is not an eviction. The selection moves back one
            // first, because a cached commit refuses another index.
            scroll(&mut session, -1);
            commit_at(&mut session, 1, epoch, CONTENTS[1], 1, 1, &[20.0]);
            assert_eq!(kinds(&drain(&mut session)), [KIND_DISPLACED]);
            assert_eq!(session.request_frame_pressure(), 1);
            let ring = drain(&mut session);
            assert_eq!(kinds(&ring), [KIND_PRESSURE]);
            assert_eq!(super::read_u32(&ring, 16 + 16 + 24), 0);
            assert_eq!(super::read_u32(&ring, 16 + 16 + 28), 0);

            // A stale removal at the selected index emits no event at all,
            // and the crossing reading it pushes counts nothing.
            assert_eq!(
                session.show_resident(1, epoch, CONTENTS[1] ^ 1, 1, 1),
                Ok(0)
            );
            let ring = drain(&mut session);
            assert_eq!(kinds(&ring), [KIND_PRESSURE]);
            assert_eq!(super::read_u32(&ring, 16 + 16 + 24), 0);
            assert_eq!(super::read_u32(&ring, 16 + 16 + 28), 0);
            assert_eq!(session.request_frame_pressure(), 1);
            let ring = drain(&mut session);
            assert_eq!(kinds(&ring), [KIND_PRESSURE]);
            assert_eq!(super::read_u32(&ring, 16 + 16 + 24), 0);

            // The release pushes its released event and a crossing reading,
            // and neither is an eviction. The reading is the second event,
            // so its counts are read at 16 + 48 into the ring.
            assert_eq!(session.release_series(5), 1);
            let ring = drain(&mut session);
            assert_eq!(kinds(&ring), [KIND_RELEASED, KIND_PRESSURE]);
            let second = 16 + 48;
            assert_eq!(super::read_u32(&ring, second + 16 + 24), 0);
            assert_eq!(super::read_u32(&ring, second + 16 + 28), 0);
        }

        #[test]
        fn a_burst_over_the_ring_capacity_counts_the_dropped() {
            // AC11's session half. 300 commits of one index into an empty
            // ring of 256 push 300 events: the first is an insert whose
            // pressure crossing is one event, and the other 299 displace.
            // 256 are held and 44 are counted in dropped, which drain_events
            // reports in its header.
            let (mut session, epoch) = cached_session(&[key(5, 0)]);
            with_budget(&mut session, 4);
            for _ in 0..300 {
                commit_at(&mut session, 0, epoch, CONTENTS[0], 1, 1, &[10.0]);
            }
            let ring = drain(&mut session);
            assert_eq!(kinds(&ring).len(), 256);
            assert_eq!(super::read_u32(&ring, 0), 256);
            assert_eq!(super::read_u32(&ring, 12), 44);
        }

        #[test]
        fn content_id_hashes_the_slot_and_drops_it() {
            // Decision 8. The slot holds the SOP Instance UID, the transfer
            // syntax UID and the encoded bytes back to back, and the two
            // lengths name the first two fields. The value over these three
            // fields is F-224 AC2's, recomputed by hand from the FNV-1a
            // definition with the length prefixes. A refusal answers None,
            // because 0 is a legitimate id, and a foreign ticket leaves the
            // slot in place.
            let (mut session, _epoch) = cached_session(&[key(5, 0)]);
            assert_eq!(session.content_id(0, 0, 0, 0), None);

            let uid = b"1.2.3";
            let transfer_syntax = b"1.2.840.10008.1.2.1";
            let mut raw = Vec::new();
            raw.extend_from_slice(uid);
            raw.extend_from_slice(transfer_syntax);
            raw.extend_from_slice(&[0, 1, 2, 3]);
            let len = u32::try_from(raw.len()).unwrap_or(0);
            let (address, ticket) = slot(&mut session, len);
            fill(&mut session, address, &raw);
            assert_eq!(session.bulk_ticket(), ticket);
            assert_eq!(session.content_id(ticket.wrapping_add(1), len, 5, 19), None);
            assert_eq!(session.bulk_ticket(), ticket);

            assert_eq!(
                session.content_id(ticket, len, 5, 19),
                Some(0x49e8_b650_ff1c_d3f1)
            );
            // The slot is dropped, so the ticket is no longer current.
            assert_eq!(session.bulk_ticket(), 0);

            // Lengths that overrun the slot are refused and drop it.
            let (address, ticket) = slot(&mut session, len);
            fill(&mut session, address, &raw);
            assert_eq!(session.content_id(ticket, len, len, 1), None);
            assert_eq!(session.bulk_ticket(), 0);
        }

        #[test]
        fn request_frame_pressure_pushes_one_reading() {
            // Decision 10. A requested reading is a pressure event with the
            // current reading and nothing else. With the budget off the
            // reading is 0 of 0.
            let (mut session, _epoch) = cached_session(&[key(5, 0)]);
            assert_eq!(session.request_frame_pressure(), 1);
            let ring = drain(&mut session);
            assert_eq!(kinds(&ring), [KIND_PRESSURE]);
            assert_eq!(read_u64(&ring, 16 + 16 + 4), 0);
            assert_eq!(read_u64(&ring, 16 + 16 + 12), 0);
        }

        #[test]
        fn a_repeat_commit_of_the_same_content_displaces() {
            // Decision 4's repeat case. The same index and the same content
            // displace the held frame with equal samples and emit one
            // displaced event, and used stays at one frame.
            let (mut session, epoch) = cached_session(&[key(5, 0)]);
            with_budget(&mut session, FRAME_BYTES);
            commit_flat(&mut session, 0, epoch, CONTENTS[0], 10.0);
            drain(&mut session);
            commit_flat(&mut session, 0, epoch, CONTENTS[0], 10.0);
            assert_eq!(session.frame_cache_pressure().used, FRAME_BYTES);
            assert_eq!(kinds(&drain(&mut session)).len(), 1);
        }
        // -----------------------------------------------------------------------
        // F-247, the remote route's mask state: the accept, the commit clear,
        // the resident restore and the cache charge, AC14 and AC15's Rust
        // session rows. The fixtures are 2 by 2 monochrome frames of stored 40,
        // so the Grey preset at the plan's window, centre 40 and width 400
        // LINEAR, draws 128, and an overlay bit draws the chosen maximum 255 on
        // both routes' quantizers, the same agreement AC12 pins.
        // -----------------------------------------------------------------------

        use ocelli_pixel::{MaskDisplay, PresentationMask};
        use ocelli_viewport::boundary::{COLORMAP_GREY, KIND_SET_COLORMAP, KIND_SET_WINDOW};

        /// One 2 by 2 overlay mask with one set bit, PS3.3 C.9.2. The overlay
        /// display is the viewer's chosen maximum, the raw P-value `0xFFFF`,
        /// whose consumer scale `65535 * 255 / 65535` is exactly the byte 255.
        fn overlay_mask(set_bit: u32) -> PresentationMask {
            PresentationMask::new(
                2,
                2,
                Some(vec![if set_bit == 0 { 0x01 } else { 0x02 }].into_boxed_slice()),
                None,
                MaskDisplay::PValue(0xFFFF),
                None,
            )
            .unwrap_or_else(|_| unreachable!("the tiny mask builds"))
        }

        /// The mask's wire form, the bytes the decode worker would copy out.
        fn mask_wire(mask: &PresentationMask) -> Vec<u8> {
            let mut wire = Vec::new();
            mask.encode(&mut wire);
            wire
        }

        /// A mask whose extent disagrees with the 2 by 2 committed frame, AC15's
        /// wrong-length mask. The extent is 2 by 3, so its one plane is
        /// ceil(6 / 8) = 1 byte.
        fn wrong_extent_mask() -> PresentationMask {
            PresentationMask::new(
                2,
                3,
                Some(vec![0x01].into_boxed_slice()),
                None,
                MaskDisplay::PValue(0xFFFF),
                None,
            )
            .unwrap_or_else(|_| unreachable!("the tiny mask builds"))
        }

        /// The Grey preset at the plan's window, so the drawn bytes are the
        /// chain's own 128 with the overlay's 255 where the mask sets a bit.
        fn apply_grey_window(session: &mut Session) {
            for (kind, payload) in [
                (KIND_SET_COLORMAP, vec![COLORMAP_GREY]),
                (KIND_SET_WINDOW, {
                    let mut payload = Vec::new();
                    payload.extend_from_slice(&40.0_f64.to_le_bytes());
                    payload.extend_from_slice(&400.0_f64.to_le_bytes());
                    payload.push(0_u8);
                    payload
                }),
            ] {
                let bytes = command_bytes(kind, &payload);
                let len = u32::try_from(bytes.len()).unwrap_or(0);
                let (address, ticket) = slot(session, len);
                fill(session, address, &bytes);
                assert_ne!(session.apply_commands(ticket, len), 0);
            }
        }

        /// Accept `wire` as the displayed frame's mask under the enabled flag.
        fn accept_mask(
            session: &mut Session,
            index: u32,
            epoch: u32,
            content: u64,
            wire: &[u8],
        ) -> Result<u32, SessionError> {
            let len = u32::try_from(wire.len()).unwrap_or(0);
            let (address, ticket) = slot(session, len);
            fill(session, address, wire);
            session.accept_presentation_mask(ticket, len, true, index, epoch, content)
        }

        /// Draw the committed frame and return one grey byte per device pixel.
        fn drawn_grey_bytes(session: &mut Session) -> Vec<u8> {
            let drawn = session
                .draw_committed_mono()
                .unwrap_or_else(|error| unreachable!("the committed draw: {error:?}"));
            assert!(drawn.wrote, "the draw wrote the frame");
            let frame = session.presented_frame();
            frame
                .chunks_exact(4)
                .filter_map(|cell| cell.first())
                .copied()
                .collect()
        }

        #[test]
        fn a_mask_accept_charges_the_cached_frame_with_the_mask() {
            let (mut session, epoch) = cached_session(&[key(5, 0)]);
            assert!(session.bind_cpu(2.0, 2.0, 1.0).is_ok());
            with_budget(&mut session, 4096);
            apply_grey_window(&mut session);
            commit_at(&mut session, 0, epoch, CONTENTS[0], 2, 2, &[40.0; 4]);
            // The samples alone: four `Stored` samples, one f32 each.
            assert_eq!(session.frame_cache_pressure().used, 16);
            drain(&mut session);

            let mask = overlay_mask(0);
            assert_eq!(
                accept_mask(&mut session, 0, epoch, CONTENTS[0], &mask_wire(&mask)),
                Ok(1)
            );
            // The charge is the samples plus the mask's actual owned bit-plane
            // capacity, one byte, plus the mask descriptor's actual size and
            // the one `Rc` allocation's own two counters, strong and weak,
            // `2 * size_of::<usize>()` by hand.
            let expected =
                16 + mask.heap_bytes() + size_of::<PresentationMask>() + 2 * size_of::<usize>();
            assert_eq!(
                session.frame_cache_pressure().used,
                expected,
                "the mask charges beside its committed samples"
            );
        }

        /// A prefetch that replaces the entry under the displayed frame's
        /// key is never relabelled as the displayed frame, F-247.
        ///
        /// The accept attaches the mask to the cached entry that answers for
        /// the displayed content and extent. A `cache_frame` between the
        /// commit and the accept puts other bytes and another content id
        /// under that key, so the accept must leave that entry alone: its
        /// content id stays its own and the resident show that follows asks
        /// for the displayed content and finds a stale entry that F-224
        /// removes. A relabelled replacement answers that show and draws the
        /// replacement's pixels, the wrong pixel this pins.
        #[test]
        fn a_mask_accept_leaves_a_prefetched_replacement_alone() {
            let (mut session, epoch) = cached_session(&[key(5, 0)]);
            assert!(session.bind_cpu(2.0, 2.0, 1.0).is_ok());
            with_budget(&mut session, 4096);
            apply_grey_window(&mut session);
            commit_at(&mut session, 0, epoch, CONTENTS[0], 2, 2, &[10.0; 4]);
            let unmasked = drawn_grey_bytes(&mut session);

            // The cine's next frame arrives under the displayed key.
            cache_at(&mut session, 0, epoch, CONTENTS[1], 2, 2, &[200.0; 4]);
            assert!(session.frame_resident(0, epoch, CONTENTS[1], 2, 2));
            assert!(!session.frame_resident(0, epoch, CONTENTS[0], 2, 2));

            let mask = overlay_mask(0);
            assert_eq!(
                accept_mask(&mut session, 0, epoch, CONTENTS[0], &mask_wire(&mask)),
                Ok(1)
            );
            // The replacement keeps its own content id and extent.
            assert!(
                !session.frame_resident(0, epoch, CONTENTS[0], 2, 2),
                "the replacement was relabelled as the displayed frame"
            );
            assert!(session.frame_resident(0, epoch, CONTENTS[1], 2, 2));

            // The mask still applies to the displayed frame itself.
            let masked = drawn_grey_bytes(&mut session);
            assert_eq!(masked.first().copied(), Some(255), "the overlay bit");
            assert_eq!(masked.get(1..), unmasked.get(1..), "the rest of the chain");
            let masked_frame = session.presented_frame().to_vec();

            // The resident show names the displayed content, finds the
            // replacement as a stale entry, removes it (F-224), returns 0,
            // and leaves the committed frame displayed.
            assert_eq!(session.show_resident(0, epoch, CONTENTS[0], 2, 2), Ok(0));
            assert!(samples_are(session.stored_samples(), &[10.0; 4]));
            assert!(session.defer_cpu_presentation().is_ok());
            assert!(session.draw_settled_committed().is_ok());
            assert_eq!(
                session.presented_frame(),
                &masked_frame[..],
                "the draw left the displayed frame's masked pixels"
            );
        }

        /// S1, the axes half of the extent predicate, F-247. A resident
        /// frame that is not square must still be found by both axes, so
        /// the accept charges its own mask beside its own eight samples. A
        /// transposed predicate misses the entry and charges nothing.
        #[test]
        fn a_non_square_frame_is_charged_its_mask_beside_its_samples() {
            let (mut session, epoch) = cached_session(&[key(5, 0)]);
            assert!(session.bind_cpu(2.0, 2.0, 1.0).is_ok());
            with_budget(&mut session, 4096);
            apply_grey_window(&mut session);
            commit_at(&mut session, 0, epoch, CONTENTS[0], 2, 4, &[40.0; 8]);
            // The samples alone: eight `Stored` samples, one f32 each.
            assert_eq!(session.frame_cache_pressure().used, 32);
            drain(&mut session);

            let mask = PresentationMask::new(
                2,
                4,
                Some(vec![0x01].into_boxed_slice()),
                None,
                MaskDisplay::PValue(0xFFFF),
                None,
            )
            .unwrap_or_else(|_| unreachable!("the tiny mask builds"));
            assert_eq!(
                accept_mask(&mut session, 0, epoch, CONTENTS[0], &mask_wire(&mask)),
                Ok(1)
            );
            let expected =
                32 + mask.heap_bytes() + size_of::<PresentationMask>() + 2 * size_of::<usize>();
            assert_eq!(
                session.frame_cache_pressure().used,
                expected,
                "a non-square resident frame still charges its mask"
            );
        }

        /// S1, the extent half of the predicate, F-247. A prefetch of the
        /// same content id at another extent under the displayed key is not
        /// the entry that answers for the displayed frame, so the accept
        /// leaves it alone and charges nothing. A content-only predicate
        /// attaches the displayed frame's mask to the 4 by 1 entry.
        #[test]
        fn a_mask_accept_leaves_same_content_other_extent_alone() {
            let (mut session, epoch) = cached_session(&[key(5, 0)]);
            assert!(session.bind_cpu(2.0, 2.0, 1.0).is_ok());
            with_budget(&mut session, 4096);
            apply_grey_window(&mut session);
            commit_at(&mut session, 0, epoch, CONTENTS[0], 2, 2, &[10.0; 4]);
            assert_eq!(session.frame_cache_pressure().used, 16);
            cache_at(&mut session, 0, epoch, CONTENTS[0], 4, 1, &[200.0; 4]);
            assert_eq!(session.frame_cache_pressure().used, 16);

            let mask = overlay_mask(0);
            assert_eq!(
                accept_mask(&mut session, 0, epoch, CONTENTS[0], &mask_wire(&mask)),
                Ok(1)
            );
            assert_eq!(
                session.frame_cache_pressure().used,
                16,
                "a 2 by 2 mask is not charged to a 4 by 1 entry"
            );
            assert!(session.frame_resident(0, epoch, CONTENTS[0], 4, 1));
        }

        /// A wire-form mask disable, `enable` false, is the same guarded
        /// arm as the accept, F-247. A prefetch that replaced the entry
        /// under the displayed key keeps its own content id and extent, the
        /// displayed frame draws unmasked, and the disabled mask is not
        /// charged to the replacement. A disable that removes whatever sits
        /// under the key and relabels it would charge the replacement and
        /// make it answer for the displayed content.
        #[test]
        fn a_mask_disable_leaves_a_prefetched_replacement_alone() {
            let (mut session, epoch) = cached_session(&[key(5, 0)]);
            assert!(session.bind_cpu(2.0, 2.0, 1.0).is_ok());
            with_budget(&mut session, 4096);
            apply_grey_window(&mut session);
            commit_at(&mut session, 0, epoch, CONTENTS[0], 2, 2, &[10.0; 4]);
            let unmasked = drawn_grey_bytes(&mut session);

            let mask = overlay_mask(0);
            let wire = mask_wire(&mask);
            assert_eq!(
                accept_mask(&mut session, 0, epoch, CONTENTS[0], &wire),
                Ok(1)
            );
            // The cine's next frame arrives under the displayed key.
            cache_at(&mut session, 0, epoch, CONTENTS[1], 2, 2, &[200.0; 4]);
            assert!(session.frame_resident(0, epoch, CONTENTS[1], 2, 2));
            assert!(!session.frame_resident(0, epoch, CONTENTS[0], 2, 2));
            let used = session.frame_cache_pressure().used;

            // The wire-form disable, `enable` false, the same guarded arm.
            let len = u32::try_from(wire.len()).unwrap_or(0);
            let (address, ticket) = slot(&mut session, len);
            fill(&mut session, address, &wire);
            assert_eq!(
                session.accept_presentation_mask(ticket, len, false, 0, epoch, CONTENTS[0]),
                Ok(1)
            );
            // The replacement keeps its own content id and extent, and the
            // disabled mask is not charged to it.
            assert!(
                session.frame_resident(0, epoch, CONTENTS[1], 2, 2),
                "the replacement was relabelled as the displayed frame"
            );
            assert!(!session.frame_resident(0, epoch, CONTENTS[0], 2, 2));
            assert_eq!(
                session.frame_cache_pressure().used,
                used,
                "the disabled mask was charged to the replacement"
            );
            assert_eq!(
                drawn_grey_bytes(&mut session),
                unmasked,
                "the disabled session draws the displayed frame unmasked"
            );
        }

        #[test]
        fn an_identical_reaccept_does_not_charge_twice() {
            let (mut session, epoch) = cached_session(&[key(5, 0)]);
            assert!(session.bind_cpu(2.0, 2.0, 1.0).is_ok());
            with_budget(&mut session, 4096);
            apply_grey_window(&mut session);
            commit_at(&mut session, 0, epoch, CONTENTS[0], 2, 2, &[40.0; 4]);
            drain(&mut session);
            let mask = overlay_mask(0);
            assert_eq!(
                accept_mask(&mut session, 0, epoch, CONTENTS[0], &mask_wire(&mask)),
                Ok(1)
            );
            let used = session.frame_cache_pressure().used;
            drain(&mut session);
            assert_eq!(drawn_grey_bytes(&mut session), [255, 128, 128, 128]);

            // The same wire again, the same flag: a no-op. No re-charge, no
            // cache event, no churn, and no invalidate: the next draw is
            // idle.
            assert_eq!(
                accept_mask(&mut session, 0, epoch, CONTENTS[0], &mask_wire(&mask)),
                Ok(1)
            );
            assert_eq!(session.frame_cache_pressure().used, used);
            assert_eq!(drain(&mut session).len(), 16, "the ring carries no event");
            let idle = session
                .draw_committed_mono()
                .unwrap_or_else(|error| unreachable!("the idle draw: {error:?}"));
            assert!(!idle.wrote, "the identical accept invalidated nothing");
        }

        #[test]
        fn a_mask_growth_evicts_a_neighbour_and_keeps_the_display_usable() {
            let keys: Vec<FrameKey> = (0..2).map(|instance| key(5, instance)).collect();
            let (mut session, epoch) = cached_session(&keys);
            assert!(session.bind_cpu(2.0, 2.0, 1.0).is_ok());
            apply_grey_window(&mut session);
            let mask = overlay_mask(0);
            // The budget fits exactly one masked frame and both bare frames.
            // The masked charge includes the one `Rc` allocation's two
            // counters, `2 * size_of::<usize>()`.
            with_budget(
                &mut session,
                16 + mask.heap_bytes() + size_of::<PresentationMask>() + 2 * size_of::<usize>(),
            );
            commit_at(&mut session, 0, epoch, CONTENTS[0], 2, 2, &[40.0; 4]);
            scroll(&mut session, 1);
            commit_at(&mut session, 1, epoch, CONTENTS[1], 2, 2, &[40.0; 4]);
            assert_eq!(session.frame_cache_pressure().used, 32);
            drain(&mut session);

            // Back to frame 0 through the resident hit, then the accept: the
            // masked reinsert no longer fits beside frame 1, which evicts.
            scroll(&mut session, -1);
            assert_eq!(session.show_resident(0, epoch, CONTENTS[0], 2, 2), Ok(1));
            assert_eq!(
                accept_mask(&mut session, 0, epoch, CONTENTS[0], &mask_wire(&mask)),
                Ok(1)
            );
            assert_eq!(
                session.frame_cache_pressure().used,
                16 + mask.heap_bytes() + size_of::<PresentationMask>() + 2 * size_of::<usize>()
            );
            assert!(session.frame_resident(0, epoch, CONTENTS[0], 2, 2));
            assert!(!session.frame_resident(1, epoch, CONTENTS[1], 2, 2));
            // The displayed frame is still usable and still masked: image pixel
            // (1,1) draws the overlay maximum, the rest the chain's own 128.
            assert_eq!(drawn_grey_bytes(&mut session), [255, 128, 128, 128]);
        }

        #[test]
        fn a_mask_growth_past_the_budget_refuses_and_keeps_the_display_usable() {
            let keys: Vec<FrameKey> = (0..2).map(|instance| key(5, instance)).collect();
            let (mut session, epoch) = cached_session(&keys);
            assert!(session.bind_cpu(2.0, 2.0, 1.0).is_ok());
            apply_grey_window(&mut session);
            with_budget(&mut session, 32);
            commit_at(&mut session, 0, epoch, CONTENTS[0], 2, 2, &[40.0; 4]);
            scroll(&mut session, 1);
            commit_at(&mut session, 1, epoch, CONTENTS[1], 2, 2, &[40.0; 4]);
            assert_eq!(session.frame_cache_pressure().used, 32);
            drain(&mut session);

            scroll(&mut session, -1);
            assert_eq!(session.show_resident(0, epoch, CONTENTS[0], 2, 2), Ok(1));
            // The masked value cannot fit any budget that holds the bare
            // frame: the insert refuses, and the entry that was removed
            // stays out. The refused insert changes nothing in the map, so
            // frame 1 keeps its sixteen bytes, and the displayed masked
            // frame is uncached.
            assert_eq!(
                accept_mask(
                    &mut session,
                    0,
                    epoch,
                    CONTENTS[0],
                    &mask_wire(&overlay_mask(0))
                ),
                Ok(1)
            );
            assert_eq!(session.frame_cache_pressure().used, 16);
            assert!(!session.frame_resident(0, epoch, CONTENTS[0], 2, 2));
            assert!(session.frame_resident(1, epoch, CONTENTS[1], 2, 2));
            // The displayed masked frame is still usable: the raster holds the
            // accepted mask and the draw writes it.
            assert_eq!(drawn_grey_bytes(&mut session), [255, 128, 128, 128]);
            // A later resident lookup misses instead of restoring an old
            // unmasked entry.
            assert_eq!(session.show_resident(0, epoch, CONTENTS[0], 2, 2), Ok(0));
        }

        #[test]
        fn a_source_change_before_accept_returns_stale_and_leaves_the_new_frame_unmasked() {
            let keys: Vec<FrameKey> = (0..2).map(|instance| key(5, instance)).collect();
            let (mut session, epoch) = cached_session(&keys);
            assert!(session.bind_cpu(2.0, 2.0, 1.0).is_ok());
            with_budget(&mut session, 4096);
            apply_grey_window(&mut session);
            commit_at(&mut session, 0, epoch, CONTENTS[0], 2, 2, &[40.0; 4]);
            assert_eq!(
                accept_mask(
                    &mut session,
                    0,
                    epoch,
                    CONTENTS[0],
                    &mask_wire(&overlay_mask(0))
                ),
                Ok(1)
            );
            assert_eq!(drawn_grey_bytes(&mut session), [255, 128, 128, 128]);
            drain(&mut session);

            // A source change: the selection moves and the new frame commits.
            scroll(&mut session, 1);
            commit_at(&mut session, 1, epoch, CONTENTS[1], 2, 2, &[40.0; 4]);
            // The old frame's accept is stale: nothing stored, nothing drawn.
            assert_eq!(
                accept_mask(
                    &mut session,
                    0,
                    epoch,
                    CONTENTS[0],
                    &mask_wire(&overlay_mask(0))
                ),
                Err(SessionError::Stale)
            );
            // The new frame draws unmasked, and a correct accept still works.
            assert_eq!(drawn_grey_bytes(&mut session), [128, 128, 128, 128]);
            assert_eq!(
                accept_mask(
                    &mut session,
                    1,
                    epoch,
                    CONTENTS[1],
                    &mask_wire(&overlay_mask(0))
                ),
                Ok(1)
            );
            assert_eq!(drawn_grey_bytes(&mut session), [255, 128, 128, 128]);
        }

        #[test]
        fn a_wrong_length_mask_refuses_and_the_valid_retry_draws_its_own_mask() {
            let keys: Vec<FrameKey> = (0..2).map(|instance| key(5, instance)).collect();
            let (mut session, epoch) = cached_session(&keys);
            assert!(session.bind_cpu(2.0, 2.0, 1.0).is_ok());
            with_budget(&mut session, 4096);
            apply_grey_window(&mut session);
            commit_at(&mut session, 0, epoch, CONTENTS[0], 2, 2, &[40.0; 4]);
            assert_eq!(
                accept_mask(
                    &mut session,
                    0,
                    epoch,
                    CONTENTS[0],
                    &mask_wire(&overlay_mask(0))
                ),
                Ok(1)
            );
            assert_eq!(drawn_grey_bytes(&mut session), [255, 128, 128, 128]);
            drain(&mut session);

            // Frame N+1 commits: the mask cleared. Its mask's pixel count
            // disagrees with the committed frame.
            scroll(&mut session, 1);
            commit_at(&mut session, 1, epoch, CONTENTS[1], 2, 2, &[40.0; 4]);
            assert_eq!(
                accept_mask(
                    &mut session,
                    1,
                    epoch,
                    CONTENTS[1],
                    &mask_wire(&wrong_extent_mask())
                ),
                Err(SessionError::Mask),
                "the wrong-length mask refuses"
            );
            // The just-committed frame draws unmasked: the previous mask was
            // cleared at the commit and the refused bytes were never stored.
            assert_eq!(drawn_grey_bytes(&mut session), [128, 128, 128, 128]);
            // The valid retry draws N+1's own mask, before and after a
            // settled draw: the accept invalidated, so the settled draw
            // writes the masked bytes and a further draw leaves them.
            assert_eq!(
                accept_mask(
                    &mut session,
                    1,
                    epoch,
                    CONTENTS[1],
                    &mask_wire(&overlay_mask(1))
                ),
                Ok(1)
            );
            let settled = session
                .draw_settled_committed()
                .unwrap_or_else(|error| unreachable!("the settled draw: {error:?}"));
            assert!(settled.wrote, "the settled draw wrote the retried mask");
            let frame = session.presented_frame();
            let after: Vec<u8> = frame
                .chunks_exact(4)
                .filter_map(|cell| cell.first())
                .copied()
                .collect();
            assert_eq!(after, [128, 255, 128, 128]);
        }

        #[test]
        fn an_omitted_mask_leaves_the_newly_committed_frame_unmasked() {
            let keys: Vec<FrameKey> = (0..2).map(|instance| key(5, instance)).collect();
            let (mut session, epoch) = cached_session(&keys);
            assert!(session.bind_cpu(2.0, 2.0, 1.0).is_ok());
            with_budget(&mut session, 4096);
            apply_grey_window(&mut session);
            commit_at(&mut session, 0, epoch, CONTENTS[0], 2, 2, &[40.0; 4]);
            assert_eq!(
                accept_mask(
                    &mut session,
                    0,
                    epoch,
                    CONTENTS[0],
                    &mask_wire(&overlay_mask(0))
                ),
                Ok(1)
            );
            assert_eq!(drawn_grey_bytes(&mut session), [255, 128, 128, 128]);

            // The same displayed frame re-committed with no mask message,
            // with no scroll in between, clears the mask: the commit is the
            // clear, D8's refused-accept leaves the new frame unmasked.
            commit_at(&mut session, 0, epoch, CONTENTS[0] ^ 1, 2, 2, &[40.0; 4]);
            assert_eq!(drawn_grey_bytes(&mut session), [128, 128, 128, 128]);
            // And the mask can still be accepted for the re-committed frame.
            assert_eq!(
                accept_mask(
                    &mut session,
                    0,
                    epoch,
                    CONTENTS[0] ^ 1,
                    &mask_wire(&overlay_mask(1))
                ),
                Ok(1)
            );
            assert_eq!(drawn_grey_bytes(&mut session), [128, 255, 128, 128]);

            // The next frame commits with no mask message at all.
            scroll(&mut session, 1);
            commit_at(&mut session, 1, epoch, CONTENTS[1], 2, 2, &[40.0; 4]);
            assert_eq!(drawn_grey_bytes(&mut session), [128, 128, 128, 128]);

            // F-324 review pass 2, D1. A commit is not a re-cache. The same
            // content id re-committed with no mask message writes a bare
            // entry, so a resident show of it draws the windowed bytes. A
            // preserve applied to `cache_committed_frame` would carry the
            // displaced entry's mask onto the re-committed one, and this
            // show would then draw 255 where the mask sets a bit.
            assert_eq!(
                accept_mask(
                    &mut session,
                    1,
                    epoch,
                    CONTENTS[1],
                    &mask_wire(&overlay_mask(1))
                ),
                Ok(1)
            );
            assert_eq!(drawn_grey_bytes(&mut session), [128, 255, 128, 128]);
            commit_at(&mut session, 1, epoch, CONTENTS[1], 2, 2, &[40.0; 4]);
            assert_eq!(drawn_grey_bytes(&mut session), [128, 128, 128, 128]);
            assert_eq!(session.show_resident(1, epoch, CONTENTS[1], 2, 2), Ok(1));
            assert_eq!(
                drawn_grey_bytes(&mut session),
                [128, 128, 128, 128],
                "a same-content re-commit leaves the resident entry unmasked"
            );

            // The table route is the same shape: a re-commit with no table
            // message writes a tableless entry, so the resident show draws
            // through the window rather than through the table.
            assert_eq!(
                accept_voi_at(&mut session, 1, epoch, CONTENTS[1], [10.0, 20.0]),
                Ok(1)
            );
            assert_eq!(drawn_grey_bytes(&mut session), [10, 10, 10, 10]);
            commit_at(&mut session, 1, epoch, CONTENTS[1], 2, 2, &[40.0; 4]);
            assert_eq!(drawn_grey_bytes(&mut session), [128, 128, 128, 128]);
            assert_eq!(session.show_resident(1, epoch, CONTENTS[1], 2, 2), Ok(1));
            assert_eq!(
                drawn_grey_bytes(&mut session),
                [128, 128, 128, 128],
                "a same-content re-commit leaves the resident entry windowed"
            );
        }

        #[test]
        fn a_mask_extent_that_only_swaps_the_axes_refuses() {
            // The plan's remote bullets name the mask's extent as the
            // committed frame's own current extent, so the session compares
            // columns and rows, never the pixel count alone: a 4 by 2 mask
            // on a 2 by 4 frame carries the same pixel count and still
            // refuses, because a transposed extent indexes different pixels.
            let (mut session, epoch) = cached_session(&[key(5, 0)]);
            with_budget(&mut session, 4096);
            commit_at(&mut session, 0, epoch, CONTENTS[0], 2, 4, &[40.0; 8]);
            let swapped = PresentationMask::new(
                4,
                2,
                Some(vec![0x03].into_boxed_slice()),
                None,
                MaskDisplay::PValue(0xFFFF),
                None,
            )
            .unwrap_or_else(|_| unreachable!("the tiny mask builds"));
            assert_eq!(
                accept_mask(&mut session, 0, epoch, CONTENTS[0], &mask_wire(&swapped)),
                Err(SessionError::Mask),
                "a same-pixel-count transposed extent is not the frame's extent"
            );
        }

        #[test]
        // The lead ruling after the remote half's review pass 1: the
        // resident-show mask restore is compiled out of the video build,
        // where no session ever holds a mask, so the test that drives it
        // is out too.
        #[cfg(not(feature = "video-worker"))]
        fn a_three_frame_masked_instance_steps_and_the_resident_return_draws_frame_zero_s_own_mask()
        {
            let keys: Vec<FrameKey> = (0..3).map(|instance| key(5, instance)).collect();
            let (mut session, epoch) = cached_session(&keys);
            assert!(session.bind_cpu(2.0, 2.0, 1.0).is_ok());
            with_budget(&mut session, 4096);
            apply_grey_window(&mut session);
            // Each frame carries its own mask: frame 0 hides image pixel (1,1)
            // and frame 1 hides (1,2), so a restored mask that is not the
            // frame's own draws its 255 in the wrong pixel.
            for (at, set_bit) in [0_u32, 1, 0].into_iter().enumerate() {
                let index = u32::try_from(at).unwrap_or(0);
                if index > 0 {
                    scroll(&mut session, 1);
                }
                let content = CONTENTS.get(at).copied().unwrap_or(0);
                commit_at(&mut session, index, epoch, content, 2, 2, &[40.0; 4]);
                assert_eq!(
                    accept_mask(
                        &mut session,
                        index,
                        epoch,
                        content,
                        &mask_wire(&overlay_mask(set_bit))
                    ),
                    Ok(1)
                );
            }
            drain(&mut session);
            assert!(session.frame_resident(0, epoch, CONTENTS[0], 2, 2));

            // Step to 1 and back to 0. The return answers from the cache and
            // draws frame 0's own mask, pixel (1,1), not frame 1's.
            scroll(&mut session, -1);
            assert_eq!(session.show_resident(1, epoch, CONTENTS[1], 2, 2), Ok(1));
            assert_eq!(drawn_grey_bytes(&mut session), [128, 255, 128, 128]);
            scroll(&mut session, -1);
            assert_eq!(session.show_resident(0, epoch, CONTENTS[0], 2, 2), Ok(1));
            assert_eq!(drawn_grey_bytes(&mut session), [255, 128, 128, 128]);
        }

        #[test]
        // The resident restore is compiled out of the video build, where no
        // session ever holds a mask, so the test that drives it is out too.
        #[cfg(not(feature = "video-worker"))]
        fn an_accepted_mask_is_held_once_and_charged_once_across_the_restore() {
            // F-247's review pass 1 ruling: the accepted mask is one
            // allocation the session, the raster and the cache entry share
            // by reference, and the cache charges that one holding. The
            // charge after the accept is the samples plus exactly one mask,
            // and a resident step away and back, whose restore takes the
            // shared handle, moves the charge nowhere and draws the mask.
            let keys: Vec<FrameKey> = (0..2).map(|instance| key(5, instance)).collect();
            let (mut session, epoch) = cached_session(&keys);
            assert!(session.bind_cpu(2.0, 2.0, 1.0).is_ok());
            with_budget(&mut session, 4096);
            apply_grey_window(&mut session);
            commit_at(&mut session, 0, epoch, CONTENTS[0], 2, 2, &[40.0; 4]);
            drain(&mut session);
            let mask = overlay_mask(0);
            assert_eq!(
                accept_mask(&mut session, 0, epoch, CONTENTS[0], &mask_wire(&mask)),
                Ok(1)
            );
            // The samples plus the one holding's own bytes: the mask's heap
            // planes, its descriptor and the `Rc` allocation's two counters,
            // `2 * size_of::<usize>()` by hand.
            let charged =
                16 + mask.heap_bytes() + size_of::<PresentationMask>() + 2 * size_of::<usize>();
            assert_eq!(
                session.frame_cache_pressure().used,
                charged,
                "one mask holding is charged beside the samples"
            );
            // The restore through the shared handle: away to frame 1 and
            // back. Frame 1's own samples stay cached beside frame 0, so
            // the restore moves the charge nowhere and the mask draws.
            scroll(&mut session, 1);
            commit_at(&mut session, 1, epoch, CONTENTS[1], 2, 2, &[40.0; 4]);
            drain(&mut session);
            let with_frame_one = session.frame_cache_pressure().used;
            assert_eq!(with_frame_one, charged + 16, "frame 1's samples alone");
            scroll(&mut session, -1);
            assert_eq!(session.show_resident(0, epoch, CONTENTS[0], 2, 2), Ok(1));
            assert_eq!(
                session.frame_cache_pressure().used,
                with_frame_one,
                "the restored entry charges the same one holding"
            );
            assert_eq!(drawn_grey_bytes(&mut session), [255, 128, 128, 128]);
        }

        #[test]
        fn a_cleared_source_and_a_new_unmasked_frame_keep_no_mask() {
            let (mut session, epoch) = cached_session(&[key(5, 0)]);
            assert!(session.bind_cpu(2.0, 2.0, 1.0).is_ok());
            with_budget(&mut session, 4096);
            apply_grey_window(&mut session);
            commit_at(&mut session, 0, epoch, CONTENTS[0], 2, 2, &[40.0; 4]);
            assert_eq!(
                accept_mask(
                    &mut session,
                    0,
                    epoch,
                    CONTENTS[0],
                    &mask_wire(&overlay_mask(0))
                ),
                Ok(1)
            );
            assert_eq!(drawn_grey_bytes(&mut session), [255, 128, 128, 128]);

            // Clear the selected source: a new stack install. Then load an
            // unmasked frame. No mask survives.
            let new_epoch = install_stack(&mut session, &[key(7, 0)]);
            assert_ne!(new_epoch, epoch);
            commit_at(&mut session, 0, new_epoch, CONTENTS[3], 2, 2, &[40.0; 4]);
            assert_eq!(drawn_grey_bytes(&mut session), [128, 128, 128, 128]);
            assert!(!session.frame_resident(0, epoch, CONTENTS[0], 2, 2));
        }

        #[test]
        fn the_flag_only_accept_toggles_the_draw_without_consuming_a_slot_or_recaching() {
            let (mut session, epoch) = cached_session(&[key(5, 0)]);
            assert!(session.bind_cpu(2.0, 2.0, 1.0).is_ok());
            with_budget(&mut session, 4096);
            apply_grey_window(&mut session);
            commit_at(&mut session, 0, epoch, CONTENTS[0], 2, 2, &[40.0; 4]);
            assert_eq!(
                accept_mask(
                    &mut session,
                    0,
                    epoch,
                    CONTENTS[0],
                    &mask_wire(&overlay_mask(0))
                ),
                Ok(1)
            );
            assert_eq!(drawn_grey_bytes(&mut session), [255, 128, 128, 128]);
            let used = session.frame_cache_pressure().used;
            drain(&mut session);

            // The toggle, ticket 0: the flag flips, no slot is consumed, no
            // cached bytes change, and the draw applies the other mask state.
            assert_eq!(
                session.accept_presentation_mask(0, 0, false, 0, epoch, CONTENTS[0]),
                Ok(1)
            );
            assert_eq!(session.frame_cache_pressure().used, used);
            assert_eq!(drain(&mut session).len(), 16, "the ring carries no event");
            assert_eq!(drawn_grey_bytes(&mut session), [128, 128, 128, 128]);
            // And back on, still with no bytes.
            assert_eq!(
                session.accept_presentation_mask(0, 0, true, 0, epoch, CONTENTS[0]),
                Ok(1)
            );
            assert_eq!(drawn_grey_bytes(&mut session), [255, 128, 128, 128]);
        }

        #[test]
        // The resident restore is compiled out of the video build, where no
        // session ever holds a mask, so the test that drives it is out too.
        #[cfg(not(feature = "video-worker"))]
        fn a_resident_return_with_the_flag_disabled_restores_no_mask() {
            // The restore's own gate, review pass 3 S1: a disabled session
            // draws a resident frame unmasked and keeps the frame's mask
            // stored for the re-enable, with no further accept. The
            // flag-only accept turns the flag off while frame 0 is
            // displayed, the step commits unmasked frame 1, and the return
            // through show_resident finds frame 0 and its cached mask but
            // applies neither while the flag is off.
            let keys: Vec<FrameKey> = (0..2).map(|instance| key(5, instance)).collect();
            let (mut session, epoch) = cached_session(&keys);
            assert!(session.bind_cpu(2.0, 2.0, 1.0).is_ok());
            with_budget(&mut session, 4096);
            apply_grey_window(&mut session);
            commit_at(&mut session, 0, epoch, CONTENTS[0], 2, 2, &[40.0; 4]);
            assert_eq!(
                accept_mask(
                    &mut session,
                    0,
                    epoch,
                    CONTENTS[0],
                    &mask_wire(&overlay_mask(0))
                ),
                Ok(1)
            );
            assert_eq!(drawn_grey_bytes(&mut session), [255, 128, 128, 128]);
            // The toggle, ticket 0, while frame 0 is displayed: the flag is
            // off and the same displayed frame draws unmasked.
            assert_eq!(
                session.accept_presentation_mask(0, 0, false, 0, epoch, CONTENTS[0]),
                Ok(1)
            );
            assert_eq!(drawn_grey_bytes(&mut session), [128, 128, 128, 128]);
            // Step to a fresh unmasked frame 1, then back. The return hits
            // frame 0 resident with its mask cached, but the flag stays
            // off, so the draw applies no mask without any further accept.
            scroll(&mut session, 1);
            commit_at(&mut session, 1, epoch, CONTENTS[1], 2, 2, &[40.0; 4]);
            drain(&mut session);
            scroll(&mut session, -1);
            assert_eq!(session.show_resident(0, epoch, CONTENTS[0], 2, 2), Ok(1));
            assert_eq!(
                drawn_grey_bytes(&mut session),
                [128, 128, 128, 128],
                "the disabled session's resident return draws unmasked"
            );
        }

        #[test]
        fn the_mask_accept_refusals_answer_the_codes_the_page_names() {
            // The bind export's error-to-answer table, review pass 3 N4:
            // the wrong-length refusal answers 3 and the wrong-extent mask
            // refusal 2, the codes the render worker names (`mask`,
            // `wrong-length`) and the page turns into sentences. The two
            // errors come from the session's own refusals, a mismatched
            // wire length first and a wrong-extent mask second.
            let (mut session, epoch) = cached_session(&[key(5, 0)]);
            assert!(session.bind_cpu(2.0, 2.0, 1.0).is_ok());
            apply_grey_window(&mut session);
            commit_at(&mut session, 0, epoch, CONTENTS[0], 2, 2, &[40.0; 4]);
            drain(&mut session);

            // A len that is not the outstanding buffer's refuses by Length.
            let wire = mask_wire(&overlay_mask(0));
            let wire_len = u32::try_from(wire.len()).unwrap_or(0);
            let (address, ticket) = slot(&mut session, wire_len);
            fill(&mut session, address, &wire);
            let refused =
                session.accept_presentation_mask(ticket, wire_len + 1, true, 0, epoch, CONTENTS[0]);
            assert_eq!(refused, Err(SessionError::Length));
            assert_eq!(super::super::accept_answer(SessionError::Length), 3);
            assert_eq!(super::super::accept_answer(SessionError::Stale), 0);

            // A fresh slot whose mask's extent disagrees with the
            // committed 2 by 2 frame refuses by Mask.
            let wrong = mask_wire(&wrong_extent_mask());
            assert_eq!(
                accept_mask(&mut session, 0, epoch, CONTENTS[0], &wrong),
                Err(SessionError::Mask)
            );
            assert_eq!(super::super::accept_answer(SessionError::Mask), 2);
        }

        // -----------------------------------------------------------------------
        // F-300 AC8, the session's VOI LUT state. The frame is 2 by 2, stored
        // 40, 40, 240 and -160, under the Grey preset at centre 40, width
        // 400 LINEAR, PS3.3 C.11.2.1.2: 40 is ((40 - 39.5) / 399 + 0.5) *
        // 255 = 127.819, which the 1024-wide ramp draws as 128, 240 is above
        // c - 0.5 + (w - 1) / 2 = 239 and draws 255, and -160 is at the lower
        // bound -160 and draws 0. The item is 8-bit, two entries, first
        // mapped 40, data [10, 20], PS3.3 C.11.2.1.1: 40 maps to entry 0,
        // 10, -160 is below the first mapped value and takes the first
        // entry, 10, and 240 is above the last mapped value 41 and takes
        // the last, 20. Its declared output range is 0 to 255, so the bytes
        // are the entries.
        // -----------------------------------------------------------------------

        fn accept_voi(
            session: &mut Session,
            epoch: u32,
            content: u64,
        ) -> Result<u32, SessionError> {
            let mut wire = Vec::new();
            for field in [2_u32, 40, 8, 2] {
                wire.extend_from_slice(&field.to_le_bytes());
            }
            for entry in [10.0_f32, 20.0] {
                wire.extend_from_slice(&entry.to_le_bytes());
            }
            let len = u32::try_from(wire.len()).unwrap_or(0);
            let (address, ticket) = slot(session, len);
            fill(session, address, &wire);
            session.accept_voi_lut(ticket, len, true, 0, epoch, content)
        }

        fn set_window_batch(session: &mut Session, centre: f64, width: f64) -> u32 {
            use ocelli_viewport::boundary::KIND_SET_WINDOW;
            let mut payload = Vec::new();
            payload.extend_from_slice(&centre.to_le_bytes());
            payload.extend_from_slice(&width.to_le_bytes());
            payload.push(0_u8);
            let bytes = command_bytes(KIND_SET_WINDOW, &payload);
            let len = u32::try_from(bytes.len()).unwrap_or(0);
            let (address, ticket) = slot(session, len);
            fill(session, address, &bytes);
            session.apply_commands(ticket, len)
        }

        #[test]
        fn a_voi_lut_accept_refuses_stale_installs_blocks_windows_and_restores() {
            const WINDOW: (u32, u32) = (0x4220_0000, 0x43c8_0000);
            let (mut session, epoch) = cached_session(&[key(5, 0)]);
            assert!(session.bind_cpu(2.0, 2.0, 1.0).is_ok());
            apply_grey_window(&mut session);
            let frame = [40.0, 40.0, 240.0, -160.0];
            commit_at(&mut session, 0, epoch, CONTENTS[0], 2, 2, &frame);
            assert_eq!(drawn_grey_bytes(&mut session), [128, 128, 255, 0]);
            let window = super::state_window(&session);
            assert_eq!((window.0, window.1), WINDOW, "centre 40, width 400");
            let bitmap = session.presented_frame().to_vec();

            // A stale epoch refuses, consumes the slot, and changes neither
            // the chain, the bitmap nor the readback.
            assert_eq!(
                accept_voi(&mut session, epoch.wrapping_add(1), CONTENTS[0]),
                Err(SessionError::Stale)
            );
            assert_eq!(
                session.bulk_ticket(),
                0,
                "the stale accept consumed its slot"
            );
            assert!(
                session
                    .viewport()
                    .presentation()
                    .chain()
                    .voi()
                    .lut()
                    .is_none()
            );
            let idle = session
                .draw_committed_mono()
                .unwrap_or_else(|error| unreachable!("the idle draw: {error:?}"));
            assert!(!idle.wrote, "a refused accept invalidates nothing");
            assert_eq!(session.presented_frame(), bitmap.as_slice());
            let window = super::state_window(&session);
            assert_eq!((window.0, window.1), WINDOW);

            // The valid accept installs the table as stage 2.
            assert_eq!(accept_voi(&mut session, epoch, CONTENTS[0]), Ok(1));
            assert_eq!(drawn_grey_bytes(&mut session), [10, 10, 20, 10]);
            let lut_state = super::state_window(&session);
            assert_eq!((lut_state.0, lut_state.1), (0, 0), "a LUT has no window");

            // A window batch is refused whole while the LUT governs.
            assert_eq!(set_window_batch(&mut session, 100.0, 50.0), 0);
            let after = super::state_window(&session);
            assert_eq!((after.0, after.1), (0, 0));
            assert!(
                session
                    .viewport()
                    .presentation()
                    .chain()
                    .voi()
                    .lut()
                    .is_some()
            );

            // Dropping the LUT restores the earlier window exactly.
            assert_eq!(
                session.accept_voi_lut(0, 0, false, 0, epoch, CONTENTS[0]),
                Ok(1)
            );
            let window = super::state_window(&session);
            assert_eq!((window.0, window.1), WINDOW, "the earlier window");
            assert_eq!(drawn_grey_bytes(&mut session), [128, 128, 255, 0]);
            assert_ne!(set_window_batch(&mut session, 100.0, 50.0), 0);
            let window = super::state_window(&session);
            assert_eq!(
                (window.0, window.1),
                (100.0_f32.to_bits(), 50.0_f32.to_bits()),
                "the same batch applies once the LUT is dropped"
            );

            // The worker's `enable 0` must name the displayed frame. One
            // naming another frame is refused and the table stays.
            assert_eq!(accept_voi(&mut session, epoch, CONTENTS[0]), Ok(1));
            assert_eq!(
                session.accept_voi_lut(0, 0, false, 0, epoch, CONTENTS[1]),
                Err(SessionError::Stale)
            );
            assert!(
                session
                    .viewport()
                    .presentation()
                    .chain()
                    .voi()
                    .lut()
                    .is_some()
            );
            // Naming the displayed frame, it restores the window under the
            // table.
            assert_eq!(
                session.accept_voi_lut(0, 0, false, 0, epoch, CONTENTS[0]),
                Ok(1)
            );
            commit_at(&mut session, 0, epoch, CONTENTS[1], 2, 2, &frame);
            assert!(
                session
                    .viewport()
                    .presentation()
                    .chain()
                    .voi()
                    .lut()
                    .is_none()
            );
            let window = super::state_window(&session);
            assert_eq!(
                (window.0, window.1),
                (100.0_f32.to_bits(), 50.0_f32.to_bits()),
                "enable 0 restored the window under the LUT"
            );
        }

        /// Accept a 2-entry 8-bit VOI LUT `[low, high]` first mapped at 40
        /// for the frame at `index`.
        fn accept_voi_at(
            session: &mut Session,
            index: u32,
            epoch: u32,
            content: u64,
            entries: [f32; 2],
        ) -> Result<u32, SessionError> {
            let mut wire = Vec::new();
            for field in [2_u32, 40, 8, 2] {
                wire.extend_from_slice(&field.to_le_bytes());
            }
            for entry in entries {
                wire.extend_from_slice(&entry.to_le_bytes());
            }
            let len = u32::try_from(wire.len()).unwrap_or(0);
            let (address, ticket) = slot(session, len);
            fill(session, address, &wire);
            session.accept_voi_lut(ticket, len, true, index, epoch, content)
        }

        fn has_voi_lut(session: &Session) -> bool {
            session
                .viewport()
                .presentation()
                .chain()
                .voi()
                .lut()
                .is_some()
        }

        /// F-300, the lead's ruling after review pass 1, S1 and S3: a table
        /// belongs to its frame and the session enforces it. Samples 40, 40,
        /// 240 and -160 under the window centre 40 width 400 LINEAR draw
        /// 128, 128, 255 and 0, PS3.3 C.11.2.1.2.1. Through the 8-bit item
        /// first mapped at 40, PS3.3 C.11.2.1.1, 40 takes the first entry,
        /// 240 is above the last mapped value 41 and takes the last, and
        /// -160 is below 40 and takes the first. `round(v * 255 / 255) = v`.
        #[test]
        fn a_voi_lut_belongs_to_its_frame_across_commits_and_resident_shows() {
            const WINDOWED: [u8; 4] = [128, 128, 255, 0];
            const TABLE_A: [u8; 4] = [10, 10, 20, 10];
            const TABLE_B: [u8; 4] = [30, 30, 60, 30];
            const WINDOW: (u32, u32) = (0x4220_0000, 0x43c8_0000);
            let (mut session, epoch) = cached_session(&[key(5, 0), key(5, 1)]);
            with_budget(&mut session, 1 << 22);
            assert!(session.bind_cpu(2.0, 2.0, 1.0).is_ok());
            apply_grey_window(&mut session);
            let frame = [40.0, 40.0, 240.0, -160.0];
            commit_at(&mut session, 0, epoch, CONTENTS[0], 2, 2, &frame);
            assert_eq!(
                accept_voi_at(&mut session, 0, epoch, CONTENTS[0], [10.0, 20.0]),
                Ok(1)
            );
            assert_eq!(drawn_grey_bytes(&mut session), TABLE_A);

            // B without a table, committed with no worker message, draws
            // through the window and never through A's table.
            scroll(&mut session, 1);
            commit_at(&mut session, 1, epoch, CONTENTS[1], 2, 2, &frame);
            assert!(!has_voi_lut(&session));
            assert_eq!(drawn_grey_bytes(&mut session), WINDOWED);

            // A resident show of A restores A's own table with no message,
            // and a show of B drops it again.
            scroll(&mut session, -1);
            assert_eq!(session.show_resident(0, epoch, CONTENTS[0], 2, 2), Ok(1));
            assert_eq!(drawn_grey_bytes(&mut session), TABLE_A);
            scroll(&mut session, 1);
            assert_eq!(session.show_resident(1, epoch, CONTENTS[1], 2, 2), Ok(1));
            assert_eq!(drawn_grey_bytes(&mut session), WINDOWED);

            // B's own table, then a show of A replaces B's table with A's
            // and keeps the window from before either table.
            assert_eq!(
                accept_voi_at(&mut session, 1, epoch, CONTENTS[1], [30.0, 60.0]),
                Ok(1)
            );
            assert_eq!(drawn_grey_bytes(&mut session), TABLE_B);
            scroll(&mut session, -1);
            assert_eq!(session.show_resident(0, epoch, CONTENTS[0], 2, 2), Ok(1));
            assert_eq!(drawn_grey_bytes(&mut session), TABLE_A);
            assert_eq!(
                session.accept_voi_lut(0, 0, false, 0, epoch, CONTENTS[0]),
                Ok(1)
            );
            let window = super::state_window(&session);
            assert_eq!(
                (window.0, window.1),
                WINDOW,
                "the window before both tables"
            );
            assert_eq!(drawn_grey_bytes(&mut session), WINDOWED);

            // `enable 0` also dropped A's kept table, while B keeps its own.
            scroll(&mut session, 1);
            assert_eq!(session.show_resident(1, epoch, CONTENTS[1], 2, 2), Ok(1));
            assert_eq!(drawn_grey_bytes(&mut session), TABLE_B);
            scroll(&mut session, -1);
            assert_eq!(session.show_resident(0, epoch, CONTENTS[0], 2, 2), Ok(1));
            assert_eq!(drawn_grey_bytes(&mut session), WINDOWED);

            // A selection change clears the source, so the commit that can
            // meet an installed table is a new commit at the same index,
            // the reviewer's case: it draws through the window, never
            // through the earlier frame's 10, 10, 20, 10.
            assert_eq!(
                accept_voi_at(&mut session, 0, epoch, CONTENTS[0], [10.0, 20.0]),
                Ok(1)
            );
            commit_at(&mut session, 0, epoch, CONTENTS[2], 2, 2, &frame);
            assert!(!has_voi_lut(&session));
            assert_eq!(drawn_grey_bytes(&mut session), WINDOWED);

            // A second table for the displayed frame replaces the first and
            // keeps the window from before both.
            assert_eq!(
                accept_voi_at(&mut session, 0, epoch, CONTENTS[2], [10.0, 20.0]),
                Ok(1)
            );
            assert_eq!(
                accept_voi_at(&mut session, 0, epoch, CONTENTS[2], [50.0, 70.0]),
                Ok(1)
            );
            assert_eq!(drawn_grey_bytes(&mut session), [50, 50, 70, 50]);
            assert_eq!(
                session.accept_voi_lut(0, 0, false, 0, epoch, CONTENTS[2]),
                Ok(1)
            );
            let window = super::state_window(&session);
            assert_eq!(
                (window.0, window.1),
                WINDOW,
                "the window before both tables"
            );
        }

        /// A prefetch that replaces the entry under the displayed frame's
        /// key is never relabelled as the displayed frame, F-300.
        ///
        /// The accept keeps the table on the cached entry that answers for
        /// the displayed content and extent. A `cache_frame` between the
        /// commit and the accept puts other bytes and another content id
        /// under that key, so the accept must leave that entry alone: the
        /// resident show that follows asks for the displayed content and finds
        /// a stale entry that F-224 removes, and the displayed frame still
        /// draws through its own table. A relabelled replacement answers that
        /// show and draws the replacement's samples through the displayed
        /// frame's table.
        #[test]
        fn a_voi_lut_accept_leaves_a_prefetched_replacement_alone() {
            let (mut session, epoch) = cached_session(&[key(5, 0)]);
            assert!(session.bind_cpu(2.0, 2.0, 1.0).is_ok());
            with_budget(&mut session, 4096);
            apply_grey_window(&mut session);
            let frame = [40.0, 40.0, 240.0, -160.0];
            commit_at(&mut session, 0, epoch, CONTENTS[0], 2, 2, &frame);

            cache_at(&mut session, 0, epoch, CONTENTS[1], 2, 2, &[200.0; 4]);
            assert!(session.frame_resident(0, epoch, CONTENTS[1], 2, 2));
            assert!(!session.frame_resident(0, epoch, CONTENTS[0], 2, 2));

            assert_eq!(accept_voi(&mut session, epoch, CONTENTS[0]), Ok(1));
            assert!(
                !session.frame_resident(0, epoch, CONTENTS[0], 2, 2),
                "the replacement was relabelled as the displayed frame"
            );
            assert!(session.frame_resident(0, epoch, CONTENTS[1], 2, 2));

            // The displayed frame still draws through its own table.
            assert_eq!(drawn_grey_bytes(&mut session), [10, 10, 20, 10]);
            let table = session.presented_frame().to_vec();

            // The resident show names the displayed content, finds the
            // replacement as a stale entry, removes it (F-224), returns 0,
            // and leaves the committed frame displayed.
            assert_eq!(session.show_resident(0, epoch, CONTENTS[0], 2, 2), Ok(0));
            assert!(samples_are(session.stored_samples(), &frame));
            assert!(session.defer_cpu_presentation().is_ok());
            assert!(session.draw_settled_committed().is_ok());
            assert_eq!(session.presented_frame(), &table[..]);
        }

        /// S2, enable 0 after a prefetch replaced the displayed key, F-300.
        ///
        /// The disable drops the table from stage 2 and only from the entry
        /// that answers for the displayed content and extent. The replacement
        /// keeps its own identity and the displayed content stays absent. A
        /// disable that removes whatever sits under the key and relabels it
        /// would make the replacement answer for the displayed content.
        #[test]
        fn a_voi_lut_disable_leaves_a_prefetched_replacement_alone() {
            let (mut session, epoch) = cached_session(&[key(5, 0)]);
            assert!(session.bind_cpu(2.0, 2.0, 1.0).is_ok());
            with_budget(&mut session, 4096);
            apply_grey_window(&mut session);
            commit_at(&mut session, 0, epoch, CONTENTS[0], 2, 2, &[40.0; 4]);
            assert_eq!(accept_voi(&mut session, epoch, CONTENTS[0]), Ok(1));
            assert!(has_voi_lut(&session));

            // The cine's next frame arrives under the displayed key.
            cache_at(&mut session, 0, epoch, CONTENTS[1], 2, 2, &[200.0; 4]);
            assert!(session.frame_resident(0, epoch, CONTENTS[1], 2, 2));
            assert!(!session.frame_resident(0, epoch, CONTENTS[0], 2, 2));

            assert_eq!(
                session.accept_voi_lut(0, 0, false, 0, epoch, CONTENTS[0]),
                Ok(1)
            );
            // The table leaves stage 2 and the replacement keeps its own
            // content id and extent.
            assert!(!has_voi_lut(&session));
            assert!(
                !session.frame_resident(0, epoch, CONTENTS[0], 2, 2),
                "the replacement was relabelled as the displayed frame"
            );
            assert!(session.frame_resident(0, epoch, CONTENTS[1], 2, 2));
        }

        /// S1, the adopted-payload precondition. A direct `keep_voi_lut`
        /// call whose content is not the displayed one is refused before
        /// the cache arm: the entry a prefetch put under the key keeps its
        /// own content, extent, charge and absence of a table. A guard that
        /// ignores the mismatch attaches the displayed frame's table to
        /// that entry.
        #[test]
        fn keep_voi_lut_refuses_a_triple_that_is_not_the_displayed_one() {
            let (mut session, epoch) = cached_session(&[key(5, 0)]);
            assert!(session.bind_cpu(2.0, 2.0, 1.0).is_ok());
            with_budget(&mut session, 4096);
            apply_grey_window(&mut session);
            commit_at(&mut session, 0, epoch, CONTENTS[0], 2, 2, &[40.0; 4]);
            cache_at(&mut session, 0, epoch, CONTENTS[1], 2, 2, &[200.0; 4]);
            assert!(session.frame_resident(0, epoch, CONTENTS[1], 2, 2));
            assert!(!session.frame_resident(0, epoch, CONTENTS[0], 2, 2));
            let used = session.frame_cache_pressure().used;

            // Index 0 matches the displayed payload, content C1 does not:
            // the precondition refuses and the C1 entry is not touched.
            let table = LutDescriptor::new(2, 40, 8, vec![10.0, 20.0])
                .unwrap_or_else(|_| unreachable!("the tiny table builds"));
            session.keep_voi_lut(0, CONTENTS[1], Some(std::rc::Rc::new(table)));

            assert_eq!(
                session.frame_cache_pressure().used,
                used,
                "the refused table was charged"
            );
            assert!(session.frame_resident(0, epoch, CONTENTS[1], 2, 2));
            assert!(!session.frame_resident(0, epoch, CONTENTS[0], 2, 2));
            let key = session
                .stack_key_at(0)
                .unwrap_or_else(|| unreachable!("index 0 has a key"));
            let entry = session
                .frames
                .remove(&key)
                .unwrap_or_else(|| unreachable!("the replacement is resident"));
            let mut restored: Vec<Stored> = Vec::new();
            entry.restore_into(&mut restored);
            assert!(
                samples_are(&restored, &[200.0; 4]),
                "the replacement's pixels"
            );
            assert!(
                entry.voi_lut_shared().is_none(),
                "the mismatched table was attached"
            );
        }

        /// S1, the `keep_voi_lut` arm's extent predicate, F-300. The
        /// displayed frame is 2 by 4 and the prefetch under its key carries
        /// the same content id at the transposed 4 by 2 extent, so the two
        /// axes are the only difference between the entry and the displayed
        /// frame. The accept leaves the 4 by 2 entry alone and charges
        /// nothing. A predicate that swaps the axes matches that entry and
        /// charges it the displayed frame's table.
        #[test]
        fn a_voi_lut_accept_leaves_a_same_content_transposed_extent_alone() {
            let (mut session, epoch) = cached_session(&[key(5, 0)]);
            assert!(session.bind_cpu(2.0, 2.0, 1.0).is_ok());
            with_budget(&mut session, 4096);
            apply_grey_window(&mut session);
            commit_at(&mut session, 0, epoch, CONTENTS[0], 2, 4, &[40.0; 8]);
            // The samples alone: eight `Stored` samples, one f32 each.
            assert_eq!(session.frame_cache_pressure().used, 32);
            cache_at(&mut session, 0, epoch, CONTENTS[0], 4, 2, &[200.0; 8]);
            assert_eq!(session.frame_cache_pressure().used, 32);
            assert!(session.frame_resident(0, epoch, CONTENTS[0], 4, 2));
            assert!(!session.frame_resident(0, epoch, CONTENTS[0], 2, 4));

            assert_eq!(accept_voi(&mut session, epoch, CONTENTS[0]), Ok(1));
            assert!(
                session.frame_resident(0, epoch, CONTENTS[0], 4, 2),
                "the transposed entry was removed"
            );
            assert_eq!(
                session.frame_cache_pressure().used,
                32,
                "the displayed frame's table was charged to the transposed entry"
            );
            let key = session
                .stack_key_at(0)
                .unwrap_or_else(|| unreachable!("index 0 has a key"));
            let entry = session
                .frames
                .remove(&key)
                .unwrap_or_else(|| unreachable!("the transposed entry is resident"));
            let mut restored: Vec<Stored> = Vec::new();
            entry.restore_into(&mut restored);
            assert!(
                samples_are(&restored, &[200.0; 8]),
                "the transposed entry's pixels"
            );
            assert!(
                entry.voi_lut_shared().is_none(),
                "the table was attached to the transposed entry"
            );
        }

        /// N1, the index half of the `keep_voi_lut` guard, F-300. The
        /// displayed payload is index 0 and the resident entry is index 1,
        /// with the same content id and extent, so the index alone decides:
        /// the guard refuses and the index 1 entry keeps its charge and its
        /// absence of a table. A guard that ignores the index attaches the
        /// displayed frame's table to that entry.
        #[test]
        fn keep_voi_lut_refuses_a_triple_whose_index_is_not_the_displayed_one() {
            let (mut session, epoch) = cached_session(&[key(5, 0), key(5, 1)]);
            assert!(session.bind_cpu(2.0, 2.0, 1.0).is_ok());
            with_budget(&mut session, 4096);
            apply_grey_window(&mut session);
            commit_at(&mut session, 0, epoch, CONTENTS[0], 2, 2, &[40.0; 4]);
            cache_at(&mut session, 1, epoch, CONTENTS[0], 2, 2, &[200.0; 4]);
            assert!(session.frame_resident(1, epoch, CONTENTS[0], 2, 2));
            let used = session.frame_cache_pressure().used;
            assert_eq!(used, 32);

            // Index 1 does not match the displayed payload at index 0,
            // though the content id and the extent both do.
            let table = LutDescriptor::new(2, 40, 8, vec![10.0, 20.0])
                .unwrap_or_else(|_| unreachable!("the tiny table builds"));
            session.keep_voi_lut(1, CONTENTS[0], Some(std::rc::Rc::new(table)));

            assert_eq!(
                session.frame_cache_pressure().used,
                used,
                "the refused table was charged"
            );
            assert!(session.frame_resident(1, epoch, CONTENTS[0], 2, 2));
            let key = session
                .stack_key_at(1)
                .unwrap_or_else(|| unreachable!("index 1 has a key"));
            let entry = session
                .frames
                .remove(&key)
                .unwrap_or_else(|| unreachable!("the index 1 entry is resident"));
            let mut restored: Vec<Stored> = Vec::new();
            entry.restore_into(&mut restored);
            assert!(
                samples_are(&restored, &[200.0; 4]),
                "the index 1 entry's pixels"
            );
            assert!(
                entry.voi_lut_shared().is_none(),
                "the mismatched table was attached"
            );
        }

        /// F-300 review pass 1, S1. A source clear drops the table with the
        /// frame it belonged to, and a snapshot restore without a table
        /// forgets the window kept under the earlier one.
        #[test]
        fn a_source_clear_and_a_snapshot_restore_forget_the_table() {
            const WINDOW: (u32, u32) = (0x4220_0000, 0x43c8_0000);
            let (mut session, epoch) = cached_session(&[key(5, 0)]);
            assert!(session.bind_cpu(2.0, 2.0, 1.0).is_ok());
            apply_grey_window(&mut session);
            let frame = [40.0, 40.0, 240.0, -160.0];
            commit_at(&mut session, 0, epoch, CONTENTS[0], 2, 2, &frame);
            assert_eq!(
                accept_voi_at(&mut session, 0, epoch, CONTENTS[0], [10.0, 20.0]),
                Ok(1)
            );
            let epoch = install_stack(&mut session, &[key(6, 0)]);
            assert!(!has_voi_lut(&session), "the clear dropped the table");
            let window = super::state_window(&session);
            assert_eq!((window.0, window.1), WINDOW);

            // A snapshot of the window centre 100 width 50, restored while
            // a table keeps 40 and 400 under it. The next table keeps the
            // restored window, so `enable 0` brings back 100 and 50.
            assert_ne!(set_window_batch(&mut session, 100.0, 50.0), 0);
            let snapshot = session.snapshot();
            assert!(!snapshot.is_empty());
            apply_grey_window(&mut session);
            commit_at(&mut session, 0, epoch, CONTENTS[1], 2, 2, &frame);
            assert_eq!(
                accept_voi_at(&mut session, 0, epoch, CONTENTS[1], [10.0, 20.0]),
                Ok(1)
            );
            assert_eq!(session.restore_snapshot(&snapshot), 0);
            assert!(!has_voi_lut(&session));
            assert_eq!(
                accept_voi_at(&mut session, 0, epoch, CONTENTS[1], [10.0, 20.0]),
                Ok(1)
            );
            assert_eq!(
                session.accept_voi_lut(0, 0, false, 0, epoch, CONTENTS[1]),
                Ok(1)
            );
            let window = super::state_window(&session);
            assert_eq!(
                (window.0, window.1),
                (100.0_f32.to_bits(), 50.0_f32.to_bits()),
                "the restored window, not the one kept before the restore"
            );
        }

        /// F-300 review pass 2, D1, the reviewer's sequence. A snapshot taken
        /// over A's table records A. Restored while A is displayed, after
        /// `enable 0`, it reinstalls A's table bound to A, so every later
        /// commit, show and `enable 0` treats it as A's. Bytes as in
        /// [`a_voi_lut_belongs_to_its_frame_across_commits_and_resident_shows`].
        #[test]
        fn a_snapshot_table_is_bound_to_the_frame_it_was_captured_on() {
            const WINDOWED: [u8; 4] = [128, 128, 255, 0];
            const TABLE_A: [u8; 4] = [10, 10, 20, 10];
            let (mut session, epoch) = cached_session(&[key(5, 0), key(5, 1)]);
            with_budget(&mut session, 1 << 22);
            assert!(session.bind_cpu(2.0, 2.0, 1.0).is_ok());
            apply_grey_window(&mut session);
            let frame = [40.0, 40.0, 240.0, -160.0];
            commit_at(&mut session, 0, epoch, CONTENTS[0], 2, 2, &frame);
            assert_eq!(
                accept_voi_at(&mut session, 0, epoch, CONTENTS[0], [10.0, 20.0]),
                Ok(1)
            );
            let snapshot = session.snapshot();
            assert!(!snapshot.is_empty());
            assert_eq!(
                session.accept_voi_lut(0, 0, false, 0, epoch, CONTENTS[0]),
                Ok(1)
            );
            assert_eq!(drawn_grey_bytes(&mut session), WINDOWED);
            assert_eq!(session.restore_snapshot(&snapshot), 0);
            assert_eq!(drawn_grey_bytes(&mut session), TABLE_A);

            // The restored table is A's: a show of A after B brings it back.
            scroll(&mut session, 1);
            commit_at(&mut session, 1, epoch, CONTENTS[1], 2, 2, &frame);
            assert_eq!(drawn_grey_bytes(&mut session), WINDOWED);
            scroll(&mut session, -1);
            assert_eq!(session.show_resident(0, epoch, CONTENTS[0], 2, 2), Ok(1));
            assert_eq!(drawn_grey_bytes(&mut session), TABLE_A);

            // A new commit at the same index drops it, and `enable 0` then
            // drops nothing and says so truthfully.
            commit_at(&mut session, 0, epoch, CONTENTS[2], 2, 2, &frame);
            assert!(!has_voi_lut(&session));
            assert_eq!(drawn_grey_bytes(&mut session), WINDOWED);
            assert_eq!(
                session.accept_voi_lut(0, 0, false, 0, epoch, CONTENTS[2]),
                Ok(1)
            );
            scroll(&mut session, 1);
            commit_at(&mut session, 1, epoch, CONTENTS[3], 2, 2, &frame);
            assert_eq!(drawn_grey_bytes(&mut session), WINDOWED);
            scroll(&mut session, -1);
            assert_eq!(session.show_resident(0, epoch, CONTENTS[2], 2, 2), Ok(1));
            assert_eq!(drawn_grey_bytes(&mut session), WINDOWED);
        }

        /// F-300 review pass 2, D1. A snapshot of A's table restored while B
        /// is displayed with its own table never installs A's table on B: it
        /// is stripped and the window kept under it, centre 40 width 400,
        /// takes its place.
        #[test]
        fn a_snapshot_table_restored_on_another_frame_is_stripped() {
            const WINDOWED: [u8; 4] = [128, 128, 255, 0];
            const WINDOW: (u32, u32) = (0x4220_0000, 0x43c8_0000);
            let (mut session, epoch) = cached_session(&[key(5, 0), key(5, 1)]);
            with_budget(&mut session, 1 << 22);
            assert!(session.bind_cpu(2.0, 2.0, 1.0).is_ok());
            apply_grey_window(&mut session);
            let frame = [40.0, 40.0, 240.0, -160.0];
            commit_at(&mut session, 0, epoch, CONTENTS[0], 2, 2, &frame);
            assert_eq!(
                accept_voi_at(&mut session, 0, epoch, CONTENTS[0], [10.0, 20.0]),
                Ok(1)
            );
            let snapshot = session.snapshot();
            scroll(&mut session, 1);
            commit_at(&mut session, 1, epoch, CONTENTS[1], 2, 2, &frame);
            assert_eq!(
                accept_voi_at(&mut session, 1, epoch, CONTENTS[1], [30.0, 60.0]),
                Ok(1)
            );
            assert_eq!(drawn_grey_bytes(&mut session), [30, 30, 60, 30]);
            assert_eq!(session.restore_snapshot(&snapshot), 0);
            assert!(!has_voi_lut(&session));
            let window = super::state_window(&session);
            assert_eq!((window.0, window.1), WINDOW);
            assert_eq!(drawn_grey_bytes(&mut session), WINDOWED);
            // B keeps its own table on its entry, and nothing is left for
            // `enable 0` to drop.
            assert_eq!(
                session.accept_voi_lut(0, 0, false, 1, epoch, CONTENTS[1]),
                Ok(1)
            );
            assert!(!has_voi_lut(&session));
        }

        /// A content identity above 2^53, 0xF000_0000_0000_0001 =
        /// 17,293,822,569,102,704,641, which a JavaScript number cannot hold.
        const WIDE_CONTENT: u64 = 0xF000_0000_0000_0001;

        /// F-300 review pass 3, D1. The bytes `session.snapshot()` writes over
        /// an installed table are the checked-in fixture the TypeScript
        /// reader parses, `packages/core/src/snapshot-voi-binding.fixture.json`,
        /// with the binding's content as the decimal string
        /// "17293822569102704641". Restoring them on the same frame
        /// reinstalls the table.
        #[test]
        fn the_bound_snapshot_bytes_are_the_typescript_fixture() {
            const FIXTURE: &[u8] =
                include_bytes!("../../../packages/core/src/snapshot-voi-binding.fixture.json");
            let (mut session, epoch) = cached_session(&[key(5, 0)]);
            with_budget(&mut session, 1 << 22);
            assert!(session.bind_cpu(2.0, 2.0, 1.0).is_ok());
            apply_grey_window(&mut session);
            let frame = [40.0, 40.0, 240.0, -160.0];
            commit_at(&mut session, 0, epoch, WIDE_CONTENT, 2, 2, &frame);
            assert_eq!(
                accept_voi_at(&mut session, 0, epoch, WIDE_CONTENT, [10.0, 20.0]),
                Ok(1)
            );
            let snapshot = session.snapshot();
            if std::env::var_os("OCELLI_PRINT_SNAPSHOT_FIXTURE").is_some() {
                println!("{}", String::from_utf8_lossy(&snapshot));
            }
            assert_eq!(
                snapshot.as_slice(),
                FIXTURE.strip_suffix(b"\n").unwrap_or(FIXTURE)
            );
            let text = String::from_utf8_lossy(&snapshot);
            assert!(text.contains("\"content\":\"17293822569102704641\""));
            assert_eq!(
                session.accept_voi_lut(0, 0, false, 0, epoch, WIDE_CONTENT),
                Ok(1)
            );
            assert_eq!(session.restore_snapshot(FIXTURE), 0);
            assert_eq!(drawn_grey_bytes(&mut session), [10, 10, 20, 10]);
        }

        /// A session showing A with table `[10, 20]` and its snapshot.
        fn snapshot_over_a(keys: &[FrameKey]) -> (Session, u32, Vec<u8>) {
            let (mut session, epoch) = cached_session(keys);
            with_budget(&mut session, 1 << 22);
            assert!(session.bind_cpu(2.0, 2.0, 1.0).is_ok());
            apply_grey_window(&mut session);
            commit_at(
                &mut session,
                0,
                epoch,
                CONTENTS[0],
                2,
                2,
                &[40.0, 40.0, 240.0, -160.0],
            );
            assert_eq!(
                accept_voi_at(&mut session, 0, epoch, CONTENTS[0], [10.0, 20.0]),
                Ok(1)
            );
            let snapshot = session.snapshot();
            assert!(!snapshot.is_empty());
            (session, epoch, snapshot)
        }

        /// F-300 review pass 3, S2. The binding names index, epoch AND
        /// content. A new commit at the same index and epoch with other
        /// content is another frame, so the restore strips A's table.
        #[test]
        fn a_snapshot_table_is_stripped_on_new_content_at_the_same_index() {
            let (mut session, epoch, snapshot) = snapshot_over_a(&[key(5, 0)]);
            commit_at(
                &mut session,
                0,
                epoch,
                CONTENTS[2],
                2,
                2,
                &[40.0, 40.0, 240.0, -160.0],
            );
            assert_eq!(session.restore_snapshot(&snapshot), 0);
            assert!(!has_voi_lut(&session));
            assert_eq!(drawn_grey_bytes(&mut session), [128, 128, 255, 0]);
        }

        /// F-300 review pass 3, S2. The same key and content committed again
        /// under a new stack epoch is a new commit, so the restore strips.
        #[test]
        fn a_snapshot_table_is_stripped_under_a_new_stack_epoch() {
            let (mut session, epoch, snapshot) = snapshot_over_a(&[key(5, 0)]);
            let restacked = install_stack(&mut session, &[key(5, 0)]);
            assert_ne!(restacked, epoch);
            apply_grey_window(&mut session);
            commit_at(
                &mut session,
                0,
                restacked,
                CONTENTS[0],
                2,
                2,
                &[40.0, 40.0, 240.0, -160.0],
            );
            assert_eq!(session.restore_snapshot(&snapshot), 0);
            assert!(!has_voi_lut(&session));
            assert_eq!(drawn_grey_bytes(&mut session), [128, 128, 255, 0]);
        }

        /// F-323 review pass 2, N4. A snapshot restore is a composition of
        /// the guarded `keep_voi_lut` arm: the snapshot of A's table
        /// restored while A is displayed reinstalls the table in stage 2,
        /// but a prefetch that replaced A's cache entry under the same key
        /// keeps its own content id and extent and is not charged the table.
        /// The pre-fix body relabels the replacement as A and charges it.
        #[test]
        fn a_snapshot_restore_leaves_a_prefetched_replacement_alone() {
            const TABLE_A: [u8; 4] = [10, 10, 20, 10];
            let (mut session, epoch, snapshot) = snapshot_over_a(&[key(5, 0)]);
            // Drop A's table so the restore is the only attach.
            assert_eq!(
                session.accept_voi_lut(0, 0, false, 0, epoch, CONTENTS[0]),
                Ok(1)
            );
            assert!(!has_voi_lut(&session));
            // The cine's next frame arrives under the displayed key.
            cache_at(&mut session, 0, epoch, CONTENTS[1], 2, 2, &[200.0; 4]);
            assert!(session.frame_resident(0, epoch, CONTENTS[1], 2, 2));
            assert!(!session.frame_resident(0, epoch, CONTENTS[0], 2, 2));
            let used = session.frame_cache_pressure().used;

            assert_eq!(session.restore_snapshot(&snapshot), 0);
            // The displayed frame draws through its own restored table.
            assert!(has_voi_lut(&session));
            assert_eq!(drawn_grey_bytes(&mut session), TABLE_A);
            // The replacement keeps its own content id and extent, and the
            // displayed frame's table is not charged to it.
            assert!(
                session.frame_resident(0, epoch, CONTENTS[1], 2, 2),
                "the replacement was relabelled as the displayed frame"
            );
            assert!(!session.frame_resident(0, epoch, CONTENTS[0], 2, 2));
            assert_eq!(
                session.frame_cache_pressure().used,
                used,
                "the displayed frame's table was charged to the replacement"
            );
        }

        /// F-300 review pass 3, S2. A version 1 record carrying a table and
        /// no binding, legacy or hand-made, names no frame, so the session
        /// strips it to the window on screen and never installs it.
        #[test]
        fn an_unbound_version_one_table_is_stripped_at_the_session() {
            let (mut session, _epoch, snapshot) = snapshot_over_a(&[key(5, 0)]);
            let text = String::from_utf8_lossy(&snapshot).into_owned();
            let cut = text.find(",\"voiBinding\":");
            assert!(cut.is_some());
            let unbound = format!("{}}}", text.get(..cut.unwrap_or(0)).unwrap_or(""));
            assert_eq!(
                session.accept_voi_lut(0, 0, false, 0, session_epoch(&session), CONTENTS[0]),
                Ok(1)
            );
            assert_eq!(session.restore_snapshot(unbound.as_bytes()), 0);
            assert!(!has_voi_lut(&session));
            let window = super::state_window(&session);
            assert_eq!((window.0, window.1), (0x4220_0000, 0x43c8_0000));
        }

        fn session_epoch(session: &Session) -> u32 {
            session.stack_epoch
        }

        // -----------------------------------------------------------------------
        // F-324, a same-content same-extent re-cache keeps the resident
        // entry's mask and VOI LUT item. A prefetch of a frame that is already
        // resident replaces its samples, and the presentation state belongs to
        // that content id and extent, so it must survive the replacement, and
        // so must its charge.
        // -----------------------------------------------------------------------

        /// F-324. Accept `wire` as the displayed frame's mask under `enable`,
        /// the wire form's own flag rather than the toggle's ticket-0 form.
        /// Gated like its one caller, AC5, so the video build does not warn.
        #[cfg(not(feature = "video-worker"))]
        fn accept_mask_with_flag(
            session: &mut Session,
            index: u32,
            epoch: u32,
            content: u64,
            enable: bool,
            wire: &[u8],
        ) -> Result<u32, SessionError> {
            let len = u32::try_from(wire.len()).unwrap_or(0);
            let (address, ticket) = slot(session, len);
            fill(session, address, wire);
            session.accept_presentation_mask(ticket, len, enable, index, epoch, content)
        }

        /// F-324 AC1. A same-content same-extent `cache_frame` of the displayed
        /// frame keeps the entry's mask, so the resident show restores it and
        /// the draw still writes the overlay maximum where the mask sets a bit.
        /// Without the fix the maskless `CommittedFrame::new` insert draws the
        /// windowed bytes instead.
        #[test]
        #[cfg(not(feature = "video-worker"))]
        fn cache_frame_keeps_the_resident_frames_mask_on_a_same_content_recache() {
            let (mut session, epoch) = cached_session(&[key(5, 0)]);
            assert!(session.bind_cpu(2.0, 2.0, 1.0).is_ok());
            with_budget(&mut session, 4096);
            apply_grey_window(&mut session);
            commit_at(&mut session, 0, epoch, CONTENTS[0], 2, 2, &[40.0; 4]);
            let mask = overlay_mask(0);
            assert_eq!(
                accept_mask(&mut session, 0, epoch, CONTENTS[0], &mask_wire(&mask)),
                Ok(1)
            );
            assert_eq!(drawn_grey_bytes(&mut session), [255, 128, 128, 128]);
            drain(&mut session);

            cache_at(&mut session, 0, epoch, CONTENTS[0], 2, 2, &[40.0; 4]);
            assert_eq!(session.show_resident(0, epoch, CONTENTS[0], 2, 2), Ok(1));
            assert_eq!(drawn_grey_bytes(&mut session), [255, 128, 128, 128]);
        }

        /// F-324 AC2. The same for the frame's own VOI LUT item: the re-cache
        /// keeps it, so the resident show installs it and the draw maps the
        /// stored samples through the entries 10 and 20.
        #[test]
        fn cache_frame_keeps_the_resident_frames_voi_lut_on_a_same_content_recache() {
            let (mut session, epoch) = cached_session(&[key(5, 0)]);
            assert!(session.bind_cpu(2.0, 2.0, 1.0).is_ok());
            with_budget(&mut session, 4096);
            apply_grey_window(&mut session);
            let frame = [40.0, 40.0, 240.0, -160.0];
            commit_at(&mut session, 0, epoch, CONTENTS[0], 2, 2, &frame);
            assert_eq!(
                accept_voi_at(&mut session, 0, epoch, CONTENTS[0], [10.0, 20.0]),
                Ok(1)
            );
            assert_eq!(drawn_grey_bytes(&mut session), [10, 10, 20, 10]);
            drain(&mut session);

            cache_at(&mut session, 0, epoch, CONTENTS[0], 2, 2, &frame);
            assert_eq!(session.show_resident(0, epoch, CONTENTS[0], 2, 2), Ok(1));
            assert_eq!(drawn_grey_bytes(&mut session), [10, 10, 20, 10]);
        }

        /// F-324 AC3. The preserve compares the content id and the extent. A
        /// re-cache of other bytes or another extent replaces the entry with a
        /// maskless and tableless value, and the charge drops to the samples.
        #[test]
        fn cache_frame_does_not_keep_a_different_contents_presentation_state() {
            let (mut session, epoch) = cached_session(&[key(5, 0)]);
            assert!(session.bind_cpu(2.0, 2.0, 1.0).is_ok());
            with_budget(&mut session, 4096);
            apply_grey_window(&mut session);
            let frame = [40.0, 40.0, 240.0, -160.0];
            commit_at(&mut session, 0, epoch, CONTENTS[0], 2, 2, &frame);
            assert_eq!(
                accept_mask(
                    &mut session,
                    0,
                    epoch,
                    CONTENTS[0],
                    &mask_wire(&overlay_mask(0))
                ),
                Ok(1)
            );
            assert_eq!(
                accept_voi_at(&mut session, 0, epoch, CONTENTS[0], [10.0, 20.0]),
                Ok(1)
            );
            assert!(session.frame_cache_pressure().used > 16);

            // Another content id at the same extent is another frame's bytes.
            cache_at(&mut session, 0, epoch, CONTENTS[1], 2, 2, &frame);
            assert_eq!(
                session.frame_cache_pressure().used,
                16,
                "the new samples alone, no inherited mask or table"
            );
            assert!(session.frame_resident(0, epoch, CONTENTS[1], 2, 2));

            // The extent is part of the identity too.
            commit_at(&mut session, 0, epoch, CONTENTS[2], 2, 2, &frame);
            assert_eq!(
                accept_mask(
                    &mut session,
                    0,
                    epoch,
                    CONTENTS[2],
                    &mask_wire(&overlay_mask(0))
                ),
                Ok(1)
            );
            assert_eq!(
                accept_voi_at(&mut session, 0, epoch, CONTENTS[2], [10.0, 20.0]),
                Ok(1)
            );
            cache_at(&mut session, 0, epoch, CONTENTS[2], 1, 1, &[40.0]);
            assert_eq!(
                session.frame_cache_pressure().used,
                4,
                "one 1 by 1 sample alone, no inherited mask or table"
            );
        }

        /// F-324 review pass 1, D1. A prefetch of other content at the same
        /// extent reaches the insert with nothing preserved, so the resident
        /// value is displaced and reported. A `get`-based preserve would
        /// remove the resident entry silently before the insert and emit no
        /// `Displaced` at all.
        #[test]
        fn cache_frame_displaces_a_resident_entry_of_other_content() {
            let (mut session, epoch) = cached_session(&[key(5, 0)]);
            assert!(session.bind_cpu(2.0, 2.0, 1.0).is_ok());
            with_budget(&mut session, 4096);
            apply_grey_window(&mut session);
            commit_at(&mut session, 0, epoch, CONTENTS[0], 2, 2, &[40.0; 4]);
            let used_before = session.frame_cache_pressure().used;
            assert_eq!(used_before, 16);
            drain(&mut session);

            cache_at(&mut session, 0, epoch, CONTENTS[1], 2, 2, &[40.0; 4]);
            let ring = drain(&mut session);
            assert_eq!(
                kinds(&ring),
                [KIND_DISPLACED],
                "a different-content re-cache displaces and does not silently remove"
            );
            assert_eq!(
                read_u64(&ring, 16 + 16 + 16),
                u64::try_from(used_before).unwrap_or(u64::MAX),
                "the displaced bytes are the resident entry's"
            );
            assert_eq!(session.frame_cache_pressure().used, 16);
            assert!(session.frame_resident(0, epoch, CONTENTS[1], 2, 2));
        }

        /// F-325 review pass 1, S1. A resident show replaces the displayed
        /// frame with the shown entry's handle even when another frame was on
        /// screen. The reachable case is a cache-only commit that displaces
        /// the displayed entry under the same key, then a resident show of the
        /// new content. A guard on the assignment (`if self.displayed
        /// .is_none()`) would keep the displaced frame's samples and draw
        /// them.
        #[test]
        fn a_resident_show_over_a_displaced_displayed_frame_draws_the_new_contents_samples() {
            let (mut session, epoch) = cached_session(&[key(5, 0)]);
            assert!(session.bind_cpu(2.0, 2.0, 1.0).is_ok());
            with_budget(&mut session, 4096);
            apply_grey_window(&mut session);
            // The displayed frame is content 0's. The Grey preset at centre
            // 40 and width 400 maps 40 to 128 and 240 to 255, so the two
            // contents' drawn bytes differ. A resident show puts content 0's
            // handle in `displayed`.
            commit_at(&mut session, 0, epoch, CONTENTS[0], 2, 2, &[40.0; 4]);
            assert_eq!(session.show_resident(0, epoch, CONTENTS[0], 2, 2), Ok(1));
            assert_eq!(drawn_grey_bytes(&mut session), [128, 128, 128, 128]);
            // A cache-only commit of other content at the same key displaces
            // the displayed entry under the same key without touching the
            // display.
            cache_at(&mut session, 0, epoch, CONTENTS[1], 2, 2, &[240.0; 4]);
            assert!(session.frame_resident(0, epoch, CONTENTS[1], 2, 2));
            // The resident show adopts the new entry's samples, so the draw is
            // the new content's, not the displaced frame's.
            assert_eq!(session.show_resident(0, epoch, CONTENTS[1], 2, 2), Ok(1));
            assert_eq!(drawn_grey_bytes(&mut session), [255, 255, 255, 255]);
        }

        /// F-324 review pass 1, D1. A refused re-cache leaves the resident
        /// entry resident and unchanged and reports only its refusal. A
        /// `get`-based preserve removes the resident entry before the refusal
        /// is reached, so the refusal leaves nothing behind.
        #[test]
        fn a_refused_recache_keeps_the_resident_entry_and_reports_only_refusal() {
            let (mut session, epoch) = cached_session(&[key(5, 0)]);
            assert!(session.bind_cpu(2.0, 2.0, 1.0).is_ok());
            with_budget(&mut session, 4096);
            apply_grey_window(&mut session);
            commit_at(&mut session, 0, epoch, CONTENTS[0], 2, 2, &[40.0; 4]);
            assert_eq!(
                accept_mask(
                    &mut session,
                    0,
                    epoch,
                    CONTENTS[0],
                    &mask_wire(&overlay_mask(0))
                ),
                Ok(1)
            );
            let masked = session.frame_cache_pressure().used;
            assert_eq!(masked, 105, "16 samples plus the 89-byte mask charge");
            // Exactly the resident charge, so a 4 by 4 colour prefetch at 192
            // bytes cannot admit.
            assert_eq!(
                session.set_frame_budget(u32::try_from(masked).unwrap_or(0)),
                1
            );
            drain(&mut session);

            cache_at(&mut session, 0, epoch, CONTENTS[1], 4, 4, &[40.0; 48]);
            let ring = drain(&mut session);
            assert_eq!(
                kinds(&ring),
                [KIND_REFUSED],
                "the refused insert reports only its refusal"
            );
            assert_eq!(
                session.frame_cache_pressure().used,
                masked,
                "the resident entry and its charge stay"
            );
            assert!(
                session.frame_resident(0, epoch, CONTENTS[0], 2, 2),
                "the resident entry stays resident"
            );
            let resident = session
                .frames
                .peek(
                    &key(5, 0),
                    &CommittedSource {
                        content: ContentId(CONTENTS[0]),
                        columns: 2,
                        rows: 2,
                    },
                )
                .unwrap_or_else(|| {
                    unreachable!("the refused insert leaves the resident entry in place")
                });
            let mut restored: Vec<Stored> = Vec::new();
            resident.restore_into(&mut restored);
            assert!(
                samples_are(&restored, &[40.0; 4]),
                "the resident samples are unchanged"
            );
            assert!(resident.mask_shared().is_some(), "the resident mask stays");
            assert!(resident.voi_lut_shared().is_none());

            // F-324 review pass 2, N7. The sink after the refusal too: the
            // displayed frame still shows from the resident entry and draws
            // what that entry holds. The mask restore is compiled out of the
            // video build, where no session holds one, so the drawn bytes
            // are asserted outside that build.
            assert_eq!(session.show_resident(0, epoch, CONTENTS[0], 2, 2), Ok(1));
            #[cfg(not(feature = "video-worker"))]
            assert_eq!(
                drawn_grey_bytes(&mut session),
                [255, 128, 128, 128],
                "the refused re-cache leaves the displayed draw as the entry holds it"
            );
        }

        /// F-324 AC4. The re-cache re-admits the same value at the same
        /// charge: `used` is unchanged, the one event is `Displaced` reporting
        /// the old entry's bytes, and nothing is evicted or refused. A preserve
        /// that charges the mask twice would refuse the insert at a budget of
        /// exactly the old total.
        #[test]
        fn cache_frame_preserves_the_presentation_charge_on_a_same_content_recache() {
            let keys = [key(5, 0), key(5, 1)];
            let (mut session, epoch) = cached_session(&keys);
            assert!(session.bind_cpu(2.0, 2.0, 1.0).is_ok());
            with_budget(&mut session, 4096);
            apply_grey_window(&mut session);
            commit_at(&mut session, 0, epoch, CONTENTS[0], 2, 2, &[40.0; 4]);
            let mask = overlay_mask(0);
            assert_eq!(
                accept_mask(&mut session, 0, epoch, CONTENTS[0], &mask_wire(&mask)),
                Ok(1)
            );
            let masked = session.frame_cache_pressure().used;
            scroll(&mut session, 1);
            commit_at(&mut session, 1, epoch, CONTENTS[1], 2, 2, &[40.0; 4]);
            scroll(&mut session, -1);
            let used = masked + 16;
            assert_eq!(session.frame_cache_pressure().used, used);
            // Exactly full, so a doubled mask charge cannot admit.
            assert_eq!(
                session.set_frame_budget(u32::try_from(used).unwrap_or(0)),
                1
            );
            drain(&mut session);

            cache_at(&mut session, 0, epoch, CONTENTS[0], 2, 2, &[40.0; 4]);
            let ring = drain(&mut session);
            assert_eq!(
                session.frame_cache_pressure().used,
                used,
                "the charge is unchanged across the re-cache"
            );
            assert_eq!(
                kinds(&ring),
                [KIND_DISPLACED],
                "the re-admission displaces and neither evicts nor refuses"
            );
            assert_eq!(
                read_u64(&ring, 16 + 16 + 16),
                u64::try_from(masked).unwrap_or(u64::MAX),
                "the displaced bytes are the masked entry's"
            );
            assert!(session.frame_resident(0, epoch, CONTENTS[0], 2, 2));
            assert!(session.frame_resident(1, epoch, CONTENTS[1], 2, 2));
        }

        /// F-324 AC5. A mask accepted under `enable` false is stored on the
        /// entry and the flag is session state. The re-cache keeps the stored
        /// mask without enabling it, and the flag-only re-enable then draws it.
        #[test]
        #[cfg(not(feature = "video-worker"))]
        fn a_disabled_mask_survives_a_same_content_recache_and_reenables() {
            let (mut session, epoch) = cached_session(&[key(5, 0)]);
            assert!(session.bind_cpu(2.0, 2.0, 1.0).is_ok());
            with_budget(&mut session, 4096);
            apply_grey_window(&mut session);
            commit_at(&mut session, 0, epoch, CONTENTS[0], 2, 2, &[40.0; 4]);
            let mask = overlay_mask(0);
            assert_eq!(
                accept_mask_with_flag(
                    &mut session,
                    0,
                    epoch,
                    CONTENTS[0],
                    false,
                    &mask_wire(&mask)
                ),
                Ok(1)
            );
            assert_eq!(drawn_grey_bytes(&mut session), [128, 128, 128, 128]);
            let used = session.frame_cache_pressure().used;
            drain(&mut session);

            cache_at(&mut session, 0, epoch, CONTENTS[0], 2, 2, &[40.0; 4]);
            assert_eq!(
                session.frame_cache_pressure().used,
                used,
                "the stored mask is still charged"
            );
            // The resident show reads the entry's kept mask. The flag is still
            // off, so the re-cache does not enable it.
            assert_eq!(session.show_resident(0, epoch, CONTENTS[0], 2, 2), Ok(1));
            assert_eq!(
                drawn_grey_bytes(&mut session),
                [128, 128, 128, 128],
                "the re-cache does not enable the stored mask"
            );
            // The flag-only re-enable applies the preserved mask.
            assert_eq!(
                session.accept_presentation_mask(0, 0, true, 0, epoch, CONTENTS[0]),
                Ok(1)
            );
            assert_eq!(drawn_grey_bytes(&mut session), [255, 128, 128, 128]);
        }

        /// F-324 AC6. The preserve is not limited to the displayed index. A
        /// mask and table accepted for the resident entry at index 1 survive a
        /// same-content prefetch of index 1 while index 0 is displayed, and the
        /// later resident show of index 1 draws both.
        #[test]
        #[cfg(not(feature = "video-worker"))]
        fn cache_frame_keeps_a_non_displayed_resident_entrys_presentation_state() {
            let keys = [key(5, 0), key(5, 1)];
            let (mut session, epoch) = cached_session(&keys);
            assert!(session.bind_cpu(2.0, 2.0, 1.0).is_ok());
            with_budget(&mut session, 4096);
            apply_grey_window(&mut session);
            let frame = [40.0, 40.0, 240.0, -160.0];
            commit_at(&mut session, 0, epoch, CONTENTS[0], 2, 2, &[40.0; 4]);
            scroll(&mut session, 1);
            commit_at(&mut session, 1, epoch, CONTENTS[1], 2, 2, &frame);
            assert_eq!(
                accept_mask(
                    &mut session,
                    1,
                    epoch,
                    CONTENTS[1],
                    &mask_wire(&overlay_mask(0))
                ),
                Ok(1)
            );
            assert_eq!(
                accept_voi_at(&mut session, 1, epoch, CONTENTS[1], [10.0, 20.0]),
                Ok(1)
            );
            let used = session.frame_cache_pressure().used;
            // Back to index 0: the prefetch below names index 1, which is not
            // the displayed frame.
            scroll(&mut session, -1);
            assert_eq!(session.viewport().scroll().index(), Some(0));
            drain(&mut session);

            cache_at(&mut session, 1, epoch, CONTENTS[1], 2, 2, &frame);
            assert_eq!(
                session.frame_cache_pressure().used,
                used,
                "the entry keeps its mask and table charge"
            );
            scroll(&mut session, 1);
            assert_eq!(session.show_resident(1, epoch, CONTENTS[1], 2, 2), Ok(1));
            assert_eq!(drawn_grey_bytes(&mut session), [255, 10, 20, 10]);
        }

        /// F-324 review pass 1, S1. The carry runs while another frame is
        /// displayed, and the display must not change: the session mask, the
        /// installed table, the generation and the drawn bytes stay exactly as
        /// they were. Frame A is resident at index 0 with its own mask and
        /// table, frame B with a different mask and table is displayed, and the
        /// prefetch names A's own key. A carry that set `self.mask` would leave
        /// B drawing with A's mask, and one that installed A's table would draw
        /// B through another frame's table.
        #[test]
        #[cfg(not(feature = "video-worker"))]
        fn cache_frame_leaves_the_displayed_frames_mask_and_table_untouched() {
            let keys = [key(5, 0), key(5, 1)];
            let (mut session, epoch) = cached_session(&keys);
            assert!(session.bind_cpu(2.0, 2.0, 1.0).is_ok());
            with_budget(&mut session, 4096);
            apply_grey_window(&mut session);
            // Frame A at index 0, resident with its own mask and table.
            commit_at(&mut session, 0, epoch, CONTENTS[0], 2, 2, &[40.0; 4]);
            assert_eq!(
                accept_mask(
                    &mut session,
                    0,
                    epoch,
                    CONTENTS[0],
                    &mask_wire(&overlay_mask(0))
                ),
                Ok(1)
            );
            assert_eq!(
                accept_voi_at(&mut session, 0, epoch, CONTENTS[0], [10.0, 20.0]),
                Ok(1)
            );
            // Frame B at index 1 is displayed, with a different mask and table.
            scroll(&mut session, 1);
            commit_at(&mut session, 1, epoch, CONTENTS[1], 2, 2, &[40.0; 4]);
            assert_eq!(
                accept_mask(
                    &mut session,
                    1,
                    epoch,
                    CONTENTS[1],
                    &mask_wire(&overlay_mask(1))
                ),
                Ok(1)
            );
            assert_eq!(
                accept_voi_at(&mut session, 1, epoch, CONTENTS[1], [50.0, 60.0]),
                Ok(1)
            );
            let mask_before = session.mask.clone();
            let table_before = session
                .viewport()
                .presentation()
                .chain()
                .voi()
                .lut()
                .cloned();
            let generation = session.viewport().generation();
            assert_eq!(drawn_grey_bytes(&mut session), [50, 255, 50, 50]);
            let drawn = session.presented_frame().to_vec();
            drain(&mut session);

            // Prefetch A's own key while B is displayed. A is resident with a
            // mask and a table, so this reaches the carry.
            cache_at(&mut session, 0, epoch, CONTENTS[0], 2, 2, &[40.0; 4]);
            assert_eq!(session.mask, mask_before, "the session mask is unchanged");
            assert_eq!(
                session.viewport().presentation().chain().voi().lut(),
                table_before.as_ref(),
                "the installed table is unchanged"
            );
            assert_eq!(
                session.viewport().generation(),
                generation,
                "the generation is unchanged"
            );
            let redrawn = session
                .draw_committed_mono()
                .unwrap_or_else(|error| unreachable!("the committed draw: {error:?}"));
            assert!(!redrawn.wrote, "nothing publishes");
            assert_eq!(
                session.presented_frame(),
                &drawn[..],
                "the drawn bytes are unchanged"
            );

            // The carry did run: A's entry kept its mask and table.
            scroll(&mut session, -1);
            assert_eq!(session.show_resident(0, epoch, CONTENTS[0], 2, 2), Ok(1));
            assert_eq!(drawn_grey_bytes(&mut session), [255, 10, 10, 10]);
        }
    }

    /// The coordinator amendment of 2026-11-15. The video route's converted
    /// samples are f32 display RGB whose matrix rounding may overshoot 255,
    /// so the draw clips at the final byte sink while the cached value stays
    /// above it, and the converted shade is remembered through interaction.
    #[test]
    fn video_converted_draw_clips_at_the_sink_and_keeps_the_cache_unclipped() {
        let built = Session::open_video(3);
        assert!(built.is_ok());
        let Ok(mut session) = built else {
            return;
        };
        // Two samples: the second source is what a scrolled command shows.
        let epoch = configure_video_stack(&mut session, 2);
        // PS3.3 C.7.6.3.1.2's rounded partial-range coefficients sum to
        // 0.8588, so neutral chroma gives (Y - 16) / 0.8588: Y 235 is
        // 255.0069864927806 and Y 89 is 85.00232883092687. The literals are
        // computed, not restated, so the fixture and the comment agree.
        let overshoot = 219.0_f32 / 0.8588_f32;
        let mid = 73.0_f32 / 0.8588_f32;
        let pixels: [f32; 3] = [overshoot, mid, 0.0];
        let mut bytes = Vec::new();
        for value in pixels {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        let len = u32::try_from(bytes.len()).map_err(|_| ()).unwrap_or(0);
        assert_ne!(len, 0);
        let (held, ticket) = slot(&mut session, len);
        fill(&mut session, held, &bytes);
        let meta = FrameMeta {
            viewport: u32::from(session.viewport().id()),
            columns: 1,
            rows: 1,
            generation: 0,
        };
        assert_eq!(
            session.commit_selected_frame(ticket, len, meta, 0, epoch),
            Ok(())
        );
        assert!(session.bind_cpu(1.0, 1.0, 1.0).is_ok());
        let drawn = session.draw_committed_video();
        assert!(drawn.is_ok(), "{drawn:?}");
        // The final byte sink clipped the overshoot; the cached sample is
        // the matrix's own unclipped output, compared bitwise because the
        // assertion is that the draw changed nothing.
        let cached_at = |index: usize| session.stored_samples().get(index).map(|s| s.0.to_bits());
        assert_eq!(cached_at(0), Some(overshoot.to_bits()));
        assert_eq!(cached_at(2), Some(0.0_f32.to_bits()));
        assert_eq!(session.presented_frame(), &[255, 85, 0, 255]);
        // The converted shade survives the interaction route.
        let interaction = session.draw_interaction();
        assert!(interaction.is_ok(), "{interaction:?}");
        // And the settled route after it.
        let settled = session.draw_settled_committed();
        assert!(settled.is_ok(), "{settled:?}");

        // A real command changes the presented pixels: scroll to sample 1,
        // whose committed value is a distinct mid grey, and draw again.
        let mut scroll = Vec::new();
        scroll.extend_from_slice(&11_u16.to_le_bytes());
        scroll.extend_from_slice(&session.viewport().id().to_le_bytes());
        scroll.extend_from_slice(&4_u32.to_le_bytes());
        scroll.extend_from_slice(&1_i32.to_le_bytes());
        let scroll_len = u32::try_from(scroll.len()).map_err(|_| ()).unwrap_or(0);
        assert_ne!(scroll_len, 0);
        let (address, ticket) = slot(&mut session, scroll_len);
        fill(&mut session, address, &scroll);
        assert_eq!(session.apply_commands(ticket, scroll_len), 1);
        let second: [f32; 3] = [60.0, 60.0, 60.0];
        let mut bytes = Vec::new();
        for value in second {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        let len = u32::try_from(bytes.len()).map_err(|_| ()).unwrap_or(0);
        assert_ne!(len, 0);
        let (held, ticket) = slot(&mut session, len);
        fill(&mut session, held, &bytes);
        let meta = FrameMeta {
            viewport: u32::from(session.viewport().id()),
            columns: 1,
            rows: 1,
            generation: 0,
        };
        assert_eq!(
            session.commit_selected_frame(ticket, len, meta, 1, epoch),
            Ok(())
        );
        assert!(session.draw_committed_video().is_ok());
        assert_eq!(session.presented_frame().first().copied(), Some(60));
    }

    #[test]
    fn a_refused_video_draw_leaves_the_previous_shade() {
        let built = Session::open_video(3);
        assert!(built.is_ok());
        let Ok(mut session) = built else {
            return;
        };
        let epoch = configure_video_stack(&mut session, 2);
        // Frame 0: one monochrome sample. Frame 1: converted RGB with a
        // non-finite channel, which the converted entry refuses.
        let (held, ticket) = slot(&mut session, 4);
        fill(&mut session, held, &40.0_f32.to_le_bytes());
        let meta = FrameMeta {
            viewport: u32::from(session.viewport().id()),
            columns: 1,
            rows: 1,
            generation: 0,
        };
        assert_eq!(
            session.commit_selected_frame(ticket, 4, meta, 0, epoch),
            Ok(())
        );
        assert!(session.bind_cpu(1.0, 1.0, 1.0).is_ok());
        assert!(session.draw_committed_mono().is_ok());
        // The video owner's own initial VOI is C 128, W 256, LINEAR, so the
        // stored 40.0 sits inside the window and displays 40 by PS3.3
        // C.11.2.1.2: ((40 - 127.5) / 255 + 0.5) * 255 = 40. That known
        // value is the visible canvas the refusal must preserve, not a
        // default the test happens to like.
        let visible: Vec<u8> = session.presented_frame().to_vec();
        assert_eq!(visible.first().copied(), Some(40));
        let mut converted = Vec::new();
        for value in [1.0, 2.0, f32::NAN] {
            converted.extend_from_slice(&value.to_le_bytes());
        }
        // The selection moves before the converted slot is taken, so the
        // commit's own precondition holds and the refusal below is the
        // draw's, not the commit's.
        let mut scroll = Vec::new();
        scroll.extend_from_slice(&11_u16.to_le_bytes());
        scroll.extend_from_slice(&session.viewport().id().to_le_bytes());
        scroll.extend_from_slice(&4_u32.to_le_bytes());
        scroll.extend_from_slice(&1_i32.to_le_bytes());
        let scroll_len = u32::try_from(scroll.len()).map_err(|_| ()).unwrap_or(0);
        assert_ne!(scroll_len, 0);
        let (address, ticket) = slot(&mut session, scroll_len);
        fill(&mut session, address, &scroll);
        assert_eq!(session.apply_commands(ticket, scroll_len), 1);
        let converted_len = u32::try_from(converted.len()).map_err(|_| ()).unwrap_or(0);
        assert_ne!(converted_len, 0);
        let (held, ticket) = slot(&mut session, converted_len);
        fill(&mut session, held, &converted);
        let meta = FrameMeta {
            viewport: u32::from(session.viewport().id()),
            columns: 1,
            rows: 1,
            generation: 0,
        };
        assert_eq!(
            session.commit_selected_frame(ticket, converted_len, meta, 1, epoch),
            Ok(())
        );
        assert!(session.draw_committed_video().is_err());
        // The refused draw leaves the remembered shade and the visible
        // pixels: the presentation is byte for byte the mono draw's.
        assert_eq!(session.presented_frame(), visible.as_slice());
        // The replacement is the caller's own transaction: a valid converted
        // frame under the same sample draws and changes the presentation.
        let replacement: [f32; 3] = [80.0, 80.0, 80.0];
        let mut bytes = Vec::new();
        for value in replacement {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        let len = u32::try_from(bytes.len()).map_err(|_| ()).unwrap_or(0);
        assert_ne!(len, 0);
        let (held, ticket) = slot(&mut session, len);
        fill(&mut session, held, &bytes);
        let meta = FrameMeta {
            viewport: u32::from(session.viewport().id()),
            columns: 1,
            rows: 1,
            generation: 0,
        };
        assert_eq!(
            session.commit_selected_frame(ticket, len, meta, 1, epoch),
            Ok(())
        );
        assert!(session.draw_committed_video().is_ok());
        assert_eq!(session.presented_frame().first().copied(), Some(80));
    }

    fn window_command(id: u16, centre: f64, width: f64, function: u8) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&7_u16.to_le_bytes());
        out.extend_from_slice(&id.to_le_bytes());
        out.extend_from_slice(&17_u32.to_le_bytes());
        out.extend_from_slice(&centre.to_le_bytes());
        out.extend_from_slice(&width.to_le_bytes());
        out.push(function);
        out
    }

    fn invert_command(id: u16, invert: bool) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&9_u16.to_le_bytes());
        out.extend_from_slice(&id.to_le_bytes());
        out.extend_from_slice(&1_u32.to_le_bytes());
        out.push(u8::from(invert));
        out
    }

    fn colormap_command(id: u16, stops: bool) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&10_u16.to_le_bytes());
        out.extend_from_slice(&id.to_le_bytes());
        out.extend_from_slice(&1_u32.to_le_bytes());
        out.push(u8::from(stops));
        out
    }

    fn preset_command(id: u16, preset: u8) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&8_u16.to_le_bytes());
        out.extend_from_slice(&id.to_le_bytes());
        out.extend_from_slice(&1_u32.to_le_bytes());
        out.push(preset);
        out
    }

    fn scroll_command(id: u16, step: i32) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&11_u16.to_le_bytes());
        out.extend_from_slice(&id.to_le_bytes());
        out.extend_from_slice(&4_u32.to_le_bytes());
        out.extend_from_slice(&step.to_le_bytes());
        out
    }

    fn apply(session: &mut Session, bytes: &[u8]) -> u32 {
        let len = u32::try_from(bytes.len()).unwrap_or(0);
        assert_ne!(len, 0);
        let (address, ticket) = slot(session, len);
        fill(session, address, bytes);
        session.apply_commands(ticket, len)
    }

    /// Section 17.4's centre, width and flag byte of the readback state.
    fn state_window(session: &Session) -> (u32, u32, u32) {
        let mut out = [0_u8; STATE_BYTES];
        assert_eq!(
            session.copy_state(&mut out),
            u32::try_from(STATE_BYTES).unwrap_or(0)
        );
        let f32_at = |at: usize| {
            let mut buf = [0_u8; 4];
            buf.copy_from_slice(out.get(at..at + 4).unwrap_or(&[0; 4]));
            f32::from_le_bytes(buf)
        };
        let flags = u32::from_le_bytes(
            out.get(80..84)
                .and_then(|slot| <[u8; 4]>::try_from(slot).ok())
                .unwrap_or([0; 4]),
        );
        (f32_at(64).to_bits(), f32_at(68).to_bits(), flags & 1)
    }

    /// The F-241 native evidence of 2026-11-17, through real commands and the
    /// Session's own converted draw. The owner's pair 20/40 reaches the
    /// converted sink as PS3.3 C.11.2.1.2's LINEAR per channel, so RGB
    /// 10, 20, 30 land on 850/13, 1700/13 and 2550/13, which round to 65,
    /// 131 and 196, and the invert gives 255 - y: 190, 124, 59. The cached
    /// samples stay bitwise unclipped.
    #[test]
    fn the_video_owner_window_reaches_the_converted_sink_and_invert_follows() {
        let built = Session::open_video(3);
        assert!(built.is_ok());
        let Ok(mut session) = built else {
            return;
        };
        let epoch = configure_video_stack(&mut session, 1);
        let id = session.viewport().id();
        let mut bytes = Vec::new();
        for value in [10.0_f32, 20.0, 30.0] {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        let len = u32::try_from(bytes.len()).unwrap_or(0);
        assert_ne!(len, 0);
        let (held, ticket) = slot(&mut session, len);
        fill(&mut session, held, &bytes);
        let meta = FrameMeta {
            viewport: u32::from(id),
            columns: 1,
            rows: 1,
            generation: 0,
        };
        assert_eq!(
            session.commit_selected_frame(ticket, len, meta, 0, epoch),
            Ok(())
        );
        assert!(session.bind_cpu(1.0, 1.0, 1.0).is_ok());
        assert_eq!(apply(&mut session, &window_command(id, 20.0, 40.0, 0)), 1);
        assert!(session.draw_committed_video().is_ok());
        assert_eq!(
            session.presented_frame().get(..3).unwrap_or(&[]),
            &[65, 131, 196],
            "LINEAR per converted channel"
        );
        assert_eq!(apply(&mut session, &invert_command(id, true)), 1);
        assert!(session.draw_committed_video().is_ok());
        assert_eq!(
            session.presented_frame().get(..3).unwrap_or(&[]),
            &[190, 124, 59],
            "the invert runs after the window"
        );
        let bits_at = |index: usize| session.stored_samples().get(index).map(|s| s.0.to_bits());
        assert_eq!(bits_at(0), Some(10.0_f32.to_bits()));
        assert_eq!(bits_at(2), Some(30.0_f32.to_bits()));

        // A generic session has no video owner. The converted draw refuses
        // with no hidden 40/1 or identity fallback, and its own pixels are
        // untouched.
        let mut generic = Session::new(require_viewport(7));
        let generic_epoch = configure_video_stack(&mut generic, 1);
        let generic_id = generic.viewport().id();
        let (held, ticket) = slot(&mut generic, len);
        fill(&mut generic, held, &bytes);
        let meta = FrameMeta {
            viewport: u32::from(generic_id),
            columns: 1,
            rows: 1,
            generation: 0,
        };
        assert_eq!(
            generic.commit_selected_frame(ticket, len, meta, 0, generic_epoch),
            Ok(())
        );
        assert!(generic.bind_cpu(1.0, 1.0, 1.0).is_ok());
        let refused = generic.draw_committed_video();
        assert!(matches!(refused, Err(RasterError::Unavailable)));
    }

    /// The cached 300 of the coordinator evidence. At the owner's pair
    /// 300/100 the window gives ((300 - 299.5) / 99 + 0.5) * 255 = 128.79,
    /// which the sink rounds to 129. A channel clipped to 255 before the
    /// window would display 13 instead, so this byte is the proof the
    /// window runs on the unclipped scratch.
    #[test]
    fn a_cached_300_windows_to_129_through_the_real_command_path() {
        let built = Session::open_video(3);
        assert!(built.is_ok());
        let Ok(mut session) = built else {
            return;
        };
        let epoch = configure_video_stack(&mut session, 1);
        let id = session.viewport().id();
        assert_eq!(apply(&mut session, &window_command(id, 300.0, 100.0, 0)), 1);
        let mut bytes = Vec::new();
        for value in [300.0_f32, -3.5, 300.0] {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        let len = u32::try_from(bytes.len()).unwrap_or(0);
        assert_ne!(len, 0);
        let (held, ticket) = slot(&mut session, len);
        fill(&mut session, held, &bytes);
        let meta = FrameMeta {
            viewport: u32::from(id),
            columns: 1,
            rows: 1,
            generation: 0,
        };
        assert_eq!(
            session.commit_selected_frame(ticket, len, meta, 0, epoch),
            Ok(())
        );
        assert!(session.bind_cpu(1.0, 1.0, 1.0).is_ok());
        assert!(session.draw_committed_video().is_ok());
        assert_eq!(
            session.presented_frame().get(..3).unwrap_or(&[]),
            &[129, 0, 129],
            "300 windows to 129 and the finite negative clamps at the sink"
        );
        let bits_at = |index: usize| session.stored_samples().get(index).map(|s| s.0.to_bits());
        assert_eq!(bits_at(0), Some(300.0_f32.to_bits()));
        assert_eq!(bits_at(1), Some((-3.5_f32).to_bits()));
    }

    /// The initializer that `bind::with_session` actually calls, under both
    /// of its feature selections. The shipping default keeps the generic
    /// identity owner, its 40/1 window and no video policy, and the
    /// dedicated video-worker build chooses the explicit video owner
    /// 128/256/off before any allocation or command, with no generic owner
    /// in between. The host feature run exercises the same function body
    /// the wasm32 video factory calls; this controls the selection itself
    /// and is not an observed browser execution.
    #[test]
    fn the_bind_initializer_selects_the_owner_of_its_own_feature() {
        let built = super::new_bind_session();
        assert!(built.is_some());
        let Some(session) = built else {
            return;
        };
        assert_eq!(session.viewport().id(), 1);
        if cfg!(feature = "video-worker") {
            assert!(session.viewport().is_video());
            assert_eq!(
                state_window(&session),
                (128.0_f32.to_bits(), 256.0_f32.to_bits(), 0)
            );
        } else {
            assert!(!session.viewport().is_video());
            assert_eq!(
                state_window(&session),
                (40.0_f32.to_bits(), 1.0_f32.to_bits(), 0)
            );
        }
    }

    /// Every native choice writer of the amendment. The initial 128/256/off
    /// choice is visible before any frame, a choice is accepted without a
    /// decode or an invented publication, an unsupported intermediate
    /// refuses the whole batch even when a LINEAR follows it, Stops is
    /// refused, Scroll and a refused window command keep the choice, the
    /// native reset is the atomic 128/256/LINEAR plus invert-off batch, and
    /// a preset stays a numeric LINEAR window that preserves the invert. A
    /// policy refusal advances no generation. A refused window command is
    /// not a refused source replacement; the source-refusal controls are
    /// the configure_stack test below.
    #[test]
    fn video_choices_validate_every_intermediate_and_preserve_the_owner() {
        let built = Session::open_video(7);
        assert!(built.is_ok());
        let Ok(mut session) = built else {
            return;
        };
        let id = session.viewport().id();
        // Native initial, before the first frame.
        assert_eq!(
            state_window(&session),
            (128.0_f32.to_bits(), 256.0_f32.to_bits(), 0)
        );
        // A valid choice with no committed frame is stored without decoding
        // or inventing a publication.
        assert_eq!(apply(&mut session, &window_command(id, 20.0, 40.0, 0)), 1);
        assert_eq!(apply(&mut session, &invert_command(id, true)), 1);
        assert_eq!(
            state_window(&session),
            (20.0_f32.to_bits(), 40.0_f32.to_bits(), 1)
        );
        assert!(session.last_meta().is_none());
        assert!(session.cpu_frame().is_empty());
        let generation = session.viewport().generation();
        // SIGMOID then LINEAR in one batch is an atomic refusal: the later
        // LINEAR cannot launder the unsupported intermediate.
        let mut laundered = window_command(id, 30.0, 50.0, 2);
        laundered.extend_from_slice(&window_command(id, 20.0, 40.0, 0));
        assert_eq!(apply(&mut session, &laundered), 0);
        assert_eq!(
            state_window(&session),
            (20.0_f32.to_bits(), 40.0_f32.to_bits(), 1)
        );
        // LINEAR_EXACT alone and Stops are refused the same way.
        assert_eq!(apply(&mut session, &window_command(id, 10.0, 20.0, 1)), 0);
        assert_eq!(apply(&mut session, &colormap_command(id, true)), 0);
        assert_eq!(
            state_window(&session),
            (20.0_f32.to_bits(), 40.0_f32.to_bits(), 1)
        );
        assert_eq!(session.viewport().generation(), generation);
        // Scroll keeps the choice. So does a refused window command, which
        // is a presentation refusal and not a source replacement.
        configure_video_stack(&mut session, 2);
        assert_eq!(apply(&mut session, &scroll_command(id, 1)), 1);
        assert_eq!(session.viewport().scroll().index(), Some(1));
        assert_eq!(
            state_window(&session),
            (20.0_f32.to_bits(), 40.0_f32.to_bits(), 1)
        );
        assert_eq!(apply(&mut session, &window_command(id, 10.0, 20.0, 2)), 0);
        assert_eq!(
            state_window(&session),
            (20.0_f32.to_bits(), 40.0_f32.to_bits(), 1)
        );
        assert_eq!(session.viewport().generation(), generation);
        // The native reset is the existing atomic batch, and the source and
        // selection survive it.
        let mut reset = window_command(id, 128.0, 256.0, 0);
        reset.extend_from_slice(&invert_command(id, false));
        assert_eq!(apply(&mut session, &reset), 2);
        assert_eq!(
            state_window(&session),
            (128.0_f32.to_bits(), 256.0_f32.to_bits(), 0)
        );
        assert_eq!(session.viewport().scroll().index(), Some(1));
        // A preset is a numeric LINEAR window that preserves the invert.
        assert_eq!(apply(&mut session, &invert_command(id, true)), 1);
        assert_eq!(apply(&mut session, &preset_command(id, 0)), 1);
        assert_eq!(
            state_window(&session),
            (40.0_f32.to_bits(), 400.0_f32.to_bits(), 1)
        );
    }

    /// Real source replacement through the production `configure_stack`
    /// seam, accepted and refused, under a nondefault video window and
    /// invert. The accepted replacement retires the old committed frame
    /// normally and preserves the owner's choice, and the new source draws
    /// with that same owner. A refused replacement is distinct from a
    /// refused window command: a foreign ticket retains its slot, an owned
    /// invalid length consumes it, and either refusal preserves the policy,
    /// pair, invert, accepted source, selection, epoch and generation while
    /// the retained draw keeps working.
    #[test]
    fn configure_stack_replacement_refuses_and_accepts_under_a_video_choice() {
        let built = Session::open_video(3);
        assert!(built.is_ok());
        let Ok(mut session) = built else {
            return;
        };
        let id = session.viewport().id();
        let epoch = configure_video_stack(&mut session, 2);
        // A nondefault choice before any frame, so the owner choice is the
        // only thing carrying through.
        assert_eq!(apply(&mut session, &window_command(id, 20.0, 40.0, 0)), 1);
        assert_eq!(apply(&mut session, &invert_command(id, true)), 1);
        assert_eq!(
            state_window(&session),
            (20.0_f32.to_bits(), 40.0_f32.to_bits(), 1)
        );
        // Accept one source and draw it through the owner's choice.
        let mut bytes = Vec::new();
        for value in [10.0_f32, 20.0, 30.0] {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        let len = u32::try_from(bytes.len()).unwrap_or(0);
        assert_ne!(len, 0);
        let meta = FrameMeta {
            viewport: u32::from(id),
            columns: 1,
            rows: 1,
            generation: 0,
        };
        let (held, ticket) = slot(&mut session, len);
        fill(&mut session, held, &bytes);
        assert_eq!(
            session.commit_selected_frame(ticket, len, meta, 0, epoch),
            Ok(())
        );
        assert!(session.bind_cpu(1.0, 1.0, 1.0).is_ok());
        assert!(session.draw_committed_video().is_ok());
        assert_eq!(
            session.presented_frame().get(..3).unwrap_or(&[]),
            &[190, 124, 59],
            "the nondefault pair with the invert reaches the sink"
        );
        let generation = session.viewport().generation();

        // A foreign ticket retains its slot and changes nothing.
        let (held, ticket) = slot(&mut session, 32);
        fill(&mut session, held, &[0_u8; 32]);
        assert_eq!(
            session.configure_stack(ticket.wrapping_add(1), 32),
            Err(SessionError::Stale)
        );
        assert_eq!(session.bulk_ticket(), ticket);
        // An owned invalid length consumes the slot and changes nothing.
        assert_eq!(
            session.configure_stack(ticket, 17),
            Err(SessionError::Length)
        );
        assert_eq!(session.bulk_ticket(), 0);
        assert_eq!(session.stack_epoch, epoch);
        assert_eq!(
            state_window(&session),
            (20.0_f32.to_bits(), 40.0_f32.to_bits(), 1)
        );
        assert_eq!(session.viewport().scroll().index(), Some(0));
        assert_eq!(session.last_meta(), Some(meta));
        assert_eq!(session.viewport().generation(), generation);
        let bits_at = |session: &Session, index: usize| {
            session.stored_samples().get(index).map(|s| s.0.to_bits())
        };
        assert_eq!(bits_at(&session, 0), Some(10.0_f32.to_bits()));
        assert_eq!(bits_at(&session, 2), Some(30.0_f32.to_bits()));
        // The accepted source is still there and still draws.
        assert!(session.draw_committed_video().is_ok());
        assert_eq!(
            session.presented_frame().get(..3).unwrap_or(&[]),
            &[190, 124, 59]
        );

        // A real accepted replacement retires the old frame normally and
        // keeps the owner's choice.
        let next = configure_video_stack(&mut session, 2);
        assert_ne!(epoch, next);
        assert_eq!(session.last_meta(), None);
        assert!(session.last_frame().is_empty());
        assert!(session.stored_samples().is_empty());
        assert_eq!(
            state_window(&session),
            (20.0_f32.to_bits(), 40.0_f32.to_bits(), 1)
        );
        // The same owner commits and draws a valid new source.
        let (held, ticket) = slot(&mut session, len);
        fill(&mut session, held, &bytes);
        assert_eq!(
            session.commit_selected_frame(ticket, len, meta, 0, next),
            Ok(())
        );
        assert!(session.draw_committed_video().is_ok());
        assert_eq!(
            session.presented_frame().get(..3).unwrap_or(&[]),
            &[190, 124, 59],
            "the replacement source draws under the preserved choice"
        );
        assert_eq!(bits_at(&session, 1), Some(20.0_f32.to_bits()));
    }

    /// A compatible restore keeps Scroll and source identity, commits the
    /// restored choice and invalidates the retained draw, so the next
    /// settled frame redraws without a decode: the stored samples are the
    /// same bits and no video_show ran. A valid generic shape that is not a
    /// compatible video candidate refuses with code 8 and leaves the
    /// retained draw alone, and a structural refusal keeps its own code.
    #[test]
    fn a_video_restore_redraws_retained_and_a_refusal_draws_nothing() {
        let built = Session::open_video(3);
        assert!(built.is_ok());
        let Ok(mut session) = built else {
            return;
        };
        let epoch = configure_video_stack(&mut session, 1);
        let id = session.viewport().id();
        let mut bytes = Vec::new();
        for value in [10.0_f32, 20.0, 30.0] {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        let len = u32::try_from(bytes.len()).unwrap_or(0);
        assert_ne!(len, 0);
        let (held, ticket) = slot(&mut session, len);
        fill(&mut session, held, &bytes);
        let meta = FrameMeta {
            viewport: u32::from(id),
            columns: 1,
            rows: 1,
            generation: 0,
        };
        assert_eq!(
            session.commit_selected_frame(ticket, len, meta, 0, epoch),
            Ok(())
        );
        assert!(session.bind_cpu(1.0, 1.0, 1.0).is_ok());
        assert_eq!(apply(&mut session, &window_command(id, 20.0, 40.0, 0)), 1);
        assert!(session.draw_committed_video().is_ok());
        assert_eq!(
            session.presented_frame().get(..3).unwrap_or(&[]),
            &[65, 131, 196]
        );
        let snapshot = session.snapshot();
        assert!(!snapshot.is_empty());
        let stored_bits: Vec<u32> = session
            .stored_samples()
            .iter()
            .map(|sample| sample.0.to_bits())
            .collect();

        // Move the choice away, so a redraw after the restore can only be
        // the restored one.
        assert_eq!(apply(&mut session, &invert_command(id, true)), 1);
        assert!(session.draw_committed_video().is_ok());
        assert_eq!(
            session.presented_frame().get(..3).unwrap_or(&[]),
            &[190, 124, 59]
        );

        // The compatible restore invalidates the retained draw and the next
        // settled draw rewrites it, without any decode: the stored samples
        // are the same bits.
        assert_eq!(session.restore_snapshot(&snapshot), 0);
        assert!(
            session.viewport().is_video(),
            "the marker is never restored"
        );
        assert_eq!(session.viewport().scroll().index(), Some(0));
        let restored_bits: Vec<u32> = session
            .stored_samples()
            .iter()
            .map(|sample| sample.0.to_bits())
            .collect();
        assert_eq!(restored_bits, stored_bits);
        let redrawn = session.draw_settled_committed();
        assert!(redrawn.is_ok(), "{redrawn:?}");
        assert!(redrawn.map(|drawn| drawn.wrote).unwrap_or(false));
        assert_eq!(
            session.presented_frame().get(..3).unwrap_or(&[]),
            &[65, 131, 196]
        );

        // A valid generic shape that is not a compatible video candidate:
        // rescale slope 2. Refusal code 8, nothing assigned, and the
        // retained frame is not invalidated.
        let presentation = Presentation::new(
            LutChain::new(
                ModalityTransform::new(None, Some(2.0), Some(0.0))
                    .unwrap_or_else(|_| unreachable!("slope 2 is in domain")),
                VoiTransform::new(None, &[40.0], &[400.0], 0, VoiFunction::Linear, 0.0, 255.0)
                    .unwrap_or_else(|_| unreachable!("window is in domain")),
                PhotometricInterpretation::Monochrome2,
                PresentationLutEvidence::Absent,
            )
            .unwrap_or_else(|_| unreachable!("chain is in domain")),
            PhotometricInterpretation::Monochrome2,
            PresentationLutEvidence::Absent,
            Colormap::Grey,
        );
        let generic = StackViewport::new(1, presentation, StackSequence::new(&[]));
        let incompatible = match generic.snapshot() {
            Ok(bytes) => bytes,
            Err(_) => unreachable!("a generic rescale snapshot encodes"),
        };
        assert!(!incompatible.is_empty());
        let before: Vec<u8> = session.presented_frame().to_vec();
        assert_eq!(session.restore_snapshot(&incompatible), 8);
        assert_eq!(session.presented_frame(), before.as_slice());
        let idle = session.draw_settled_committed();
        assert!(idle.is_ok(), "{idle:?}");
        assert!(!idle.map(|drawn| drawn.wrote).unwrap_or(true));
        // Structural errors keep their own codes. A valid record whose
        // magic is wrong is a BadMagic; bytes that are not one JSON value
        // are a Json.
        let text = String::from_utf8(snapshot.clone()).unwrap_or_default();
        let corrupted = if text.contains("\"OCS1\"") {
            text.replacen("\"OCS1\"", "\"OCS2\"", 1)
        } else {
            unreachable!("the snapshot names its own magic");
        };
        assert_eq!(session.restore_snapshot(corrupted.as_bytes()), 4);
        assert_eq!(session.restore_snapshot(b"[]"), 3);
        assert_eq!(session.presented_frame(), before.as_slice());
    }

    fn aspect_source() -> (Session, FramePayloadIdentity) {
        let mut session = Session::new(require_viewport(7));
        assert_eq!(session.bind_cpu(400.0, 400.0, 1.0), Ok([400, 400]));
        let epoch = configure_video_stack(&mut session, 2);
        assert_eq!(session.set_frame_budget(1024), 1);
        let bytes = [1.0_f32; 16]
            .into_iter()
            .flat_map(f32::to_le_bytes)
            .collect::<Vec<_>>();
        let (address, ticket) = slot(&mut session, 64);
        fill(&mut session, address, &bytes);
        let meta = FrameMeta {
            viewport: 7,
            columns: 4,
            rows: 4,
            generation: 9,
        };
        assert_eq!(
            session.commit_cached_frame(ticket, 64, meta, 0, epoch, 55),
            Ok(())
        );
        (
            session,
            FramePayloadIdentity {
                index: 0,
                epoch,
                content: 55,
                columns: 4,
                rows: 4,
            },
        )
    }

    fn aspect_packet() -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&1_u16.to_le_bytes());
        bytes.extend_from_slice(&7_u16.to_le_bytes());
        bytes.extend_from_slice(&24_u32.to_le_bytes());
        bytes.extend_from_slice(&400.0_f64.to_le_bytes());
        bytes.extend_from_slice(&400.0_f64.to_le_bytes());
        bytes.extend_from_slice(&4_u32.to_le_bytes());
        bytes.extend_from_slice(&4_u32.to_le_bytes());
        bytes
    }

    fn apply_aspect(session: &mut Session, bytes: &[u8], identity: FramePayloadIdentity) -> u32 {
        let len = u32::try_from(bytes.len()).unwrap_or_default();
        let (address, ticket) = slot(session, len);
        fill(session, address, bytes);
        session.apply_frame_commands_with_aspect(ticket, len, identity, 2.0, 1.0)
    }

    #[test]
    fn aspect_transaction_qualifies_actual_adopted_payload_not_cache_residency() {
        let (mut session, identity) = aspect_source();
        let bytes = aspect_packet();
        assert_eq!(apply_aspect(&mut session, &bytes, identity), 1);
        let actual = session.viewport().view().image_to_canvas(0.0, 0.0, 4, 4);
        assert_eq!(
            (actual.0.to_bits(), actual.1.to_bits()),
            (100.0_f64.to_bits(), 0.0_f64.to_bits())
        );
        assert!(session.frame_resident(0, identity.epoch, 55, 4, 4));
        assert_eq!(session.set_frame_budget(0), 1);
        assert!(!session.frame_resident(0, identity.epoch, 55, 4, 4));
        // The independently held selected samples remain usable after cache eviction.
        assert_eq!(apply_aspect(&mut session, &bytes, identity), 1);
        let before = session.viewport().snapshot().ok();
        for wrong in [
            FramePayloadIdentity {
                index: 1,
                ..identity
            },
            FramePayloadIdentity {
                epoch: identity.epoch + 1,
                ..identity
            },
            FramePayloadIdentity {
                content: 56,
                ..identity
            },
            FramePayloadIdentity {
                columns: 5,
                ..identity
            },
            FramePayloadIdentity {
                rows: 5,
                ..identity
            },
        ] {
            assert_eq!(apply_aspect(&mut session, &bytes, wrong), 0);
            assert_eq!(session.viewport().snapshot().ok(), before);
        }
        assert_eq!(apply(&mut session, &scroll_command(7, 1)), 1);
        assert_eq!(apply_aspect(&mut session, &bytes, identity), 0);
        assert_eq!(apply(&mut session, &scroll_command(7, -1)), 1);
        // Returning the selection cannot resurrect the cleared adopted payload.
        assert_eq!(apply_aspect(&mut session, &bytes, identity), 0);
        assert_eq!(session.show_resident(0, identity.epoch, 55, 4, 4), Ok(0));
        assert_eq!(apply_aspect(&mut session, &bytes, identity), 0);
    }

    #[test]
    fn shape_refusal_of_a_later_commit_keeps_the_adopted_payload() {
        // F-279 refuses a commit whose byte count is neither 4 nor 12 per
        // pixel, and docs/lld/cache.md says that refusal preserves the
        // visible output. F-202 clears the adopted payload identity on a
        // successful commit. The refusal must run first, so a refused commit
        // leaves the identity the aspect transaction still qualifies on.
        let (mut session, identity) = aspect_source();
        let epoch = identity.epoch;
        let old_pixels = session.cpu_frame().to_vec();
        // 60 bytes for a 4 by 4 frame is 15 f32 samples, one short of mono.
        let (address, ticket) = slot(&mut session, 60);
        fill(&mut session, address, &[0_u8; 60]);
        let meta = FrameMeta {
            viewport: 7,
            columns: 4,
            rows: 4,
            generation: 10,
        };
        assert_eq!(
            session.commit_cached_frame(ticket, 60, meta, 0, epoch, 56),
            Err(SessionError::Shape)
        );
        assert_eq!(session.cpu_frame(), old_pixels);
        let bytes = aspect_packet();
        assert_eq!(apply_aspect(&mut session, &bytes, identity), 1);
    }

    #[test]
    fn aspect_transaction_ticket_and_legacy_commit_refusals_preserve_the_current_camera() {
        let (mut session, identity) = aspect_source();
        let bytes = aspect_packet();
        assert_eq!(apply_aspect(&mut session, &bytes, identity), 1);
        assert!(
            matches!(session.draw_committed_mono(), Ok(result) if result.wrote && result.extent == [400, 400])
        );
        let old_pixels = session.cpu_frame().to_vec();
        let before = session.viewport().snapshot().ok();
        let generation = session.viewport().generation();
        let flags = session.viewport().flags();
        let (address, ticket) = slot(&mut session, u32::try_from(bytes.len()).unwrap_or_default());
        fill(&mut session, address, &bytes);
        assert_eq!(
            session.apply_frame_commands_with_aspect(ticket + 1, 32, identity, 2.0, 1.0),
            0
        );
        assert_eq!(session.bulk_ticket(), ticket);
        assert_eq!(
            session.apply_frame_commands_with_aspect(ticket, 31, identity, 2.0, 1.0),
            0
        );
        assert_eq!(session.bulk_ticket(), 0);
        assert_eq!(session.viewport().snapshot().ok(), before);
        assert_eq!(session.viewport().generation(), generation);
        assert_eq!(session.viewport().flags(), flags);
        assert_eq!(session.cpu_frame(), old_pixels);
        let mut bad_map = aspect_packet();
        for range in [8..16, 16..24] {
            if let Some(field) = bad_map.get_mut(range) {
                field.copy_from_slice(&1e50_f64.to_le_bytes());
            }
        }
        for invalid in [
            window_command(7, 40.0, 0.0, 0),
            bad_map,
            scroll_command(7, 0),
        ] {
            assert_eq!(apply_aspect(&mut session, &invalid, identity), 0);
            assert_eq!(session.viewport().snapshot().ok(), before);
            assert_eq!(session.viewport().generation(), generation);
            assert_eq!(session.viewport().flags(), flags);
            assert_eq!(session.cpu_frame(), old_pixels);
        }
        assert_eq!(apply_aspect(&mut session, &[], identity), 0);
        assert_eq!(session.viewport().snapshot().ok(), before);
        assert_eq!(session.viewport().generation(), generation);
        assert_eq!(session.viewport().flags(), flags);
        // A successful legacy selected commit has no content identity authority.
        let (address, ticket) = slot(&mut session, 64);
        fill(&mut session, address, &[0; 64]);
        let meta = FrameMeta {
            viewport: 7,
            columns: 4,
            rows: 4,
            generation: 10,
        };
        assert_eq!(
            session.commit_selected_frame(ticket, 64, meta, 0, identity.epoch),
            Ok(())
        );
        assert_eq!(apply_aspect(&mut session, &bytes, identity), 0);
    }
    #[test]
    fn aspect_identity_is_reestablished_only_by_actual_resident_adoption() {
        let (mut session, identity) = aspect_source();
        let bytes = aspect_packet();
        assert_eq!(apply(&mut session, &scroll_command(7, 1)), 1);
        assert_eq!(apply(&mut session, &scroll_command(7, -1)), 1);
        assert_eq!(apply_aspect(&mut session, &bytes, identity), 0);
        assert_eq!(session.show_resident(0, identity.epoch, 55, 4, 4), Ok(1));
        assert_eq!(apply_aspect(&mut session, &bytes, identity), 1);
        let new_epoch = configure_video_stack(&mut session, 2);
        assert_ne!(new_epoch, identity.epoch);
        assert_eq!(apply_aspect(&mut session, &bytes, identity), 0);
        // Even a real cache entry and updated epoch do not adopt samples.
        let current = FramePayloadIdentity {
            epoch: new_epoch,
            ..identity
        };
        assert_eq!(apply_aspect(&mut session, &bytes, current), 0);
        assert_eq!(session.show_resident(0, new_epoch, 55, 4, 4), Ok(1));
        assert_eq!(apply_aspect(&mut session, &bytes, current), 1);
    }

    /// F-325. The u16 wire's session half.
    ///
    /// A commit from words builds the entry `new_compact` builds from the same
    /// samples, word for word, charges the same bytes and answers under the same
    /// content id, and draws the same pixels. A wire that is not one or three
    /// words per extent pixel is refused with `Shape` and changes nothing. A
    /// prefetch from words caches the entry without touching the display.
    mod u16_wire {
        use ocelli_cache::{
            Budgeted, CommittedSource, CompactSamples, ContentId, FrameKey, FrameLookup, SeriesId,
        };
        use ocelli_core::Stored;
        use ocelli_pixel::{MaskDisplay, PresentationMask};

        use super::{FrameMeta, Session, SessionError};
        use super::{fill, require_viewport, slot};

        const SIDE: u32 = 512;
        /// The sample count of a 512 by 512 frame.
        const PIXELS: usize = 512 * 512;

        fn key(series: u64, instance: u32) -> FrameKey {
            FrameKey::new(SeriesId(series), instance, 0)
        }

        fn install_stack(session: &mut Session, keys: &[FrameKey]) -> u32 {
            let mut raw = Vec::new();
            for frame_key in keys {
                raw.extend_from_slice(&frame_key.series.0.to_le_bytes());
                raw.extend_from_slice(&frame_key.instance.to_le_bytes());
                raw.extend_from_slice(&frame_key.frame.to_le_bytes());
            }
            let len = u32::try_from(raw.len()).unwrap_or(0);
            let (address, ticket) = slot(session, len);
            fill(session, address, &raw);
            let epoch = session.configure_stack(ticket, len).unwrap_or(0);
            assert_ne!(epoch, 0);
            epoch
        }

        fn cached_session(keys: &[FrameKey]) -> (Session, u32) {
            let mut session = Session::new(require_viewport(7));
            assert!(
                session
                    .bind_cpu(f64::from(SIDE), f64::from(SIDE), 1.0)
                    .is_ok()
            );
            let epoch = install_stack(&mut session, keys);
            (session, epoch)
        }

        fn meta(columns: u32, rows: u32) -> FrameMeta {
            FrameMeta {
                viewport: 7,
                columns,
                rows,
                generation: 0,
            }
        }

        fn f32_wire(samples: &[f32]) -> Vec<u8> {
            let mut bytes = Vec::with_capacity(samples.len() * 4);
            for value in samples {
                bytes.extend_from_slice(&value.to_le_bytes());
            }
            bytes
        }

        fn u16_wire(words: &[u16]) -> Vec<u8> {
            let mut bytes = Vec::with_capacity(words.len() * 2);
            for word in words {
                bytes.extend_from_slice(&word.to_le_bytes());
            }
            bytes
        }

        /// Fill the slot with `bytes` and take its ticket and length.
        fn staged(session: &mut Session, bytes: &[u8]) -> (u32, u32) {
            let len = u32::try_from(bytes.len()).unwrap_or(0);
            let (address, ticket) = slot(session, len);
            fill(session, address, bytes);
            (ticket, len)
        }

        fn commit_f32(
            session: &mut Session,
            bytes: &[u8],
            index: u32,
            epoch: u32,
            content: u64,
        ) -> Result<(), SessionError> {
            commit_f32_at(session, bytes, index, epoch, content, SIDE, SIDE)
        }

        fn commit_f32_at(
            session: &mut Session,
            bytes: &[u8],
            index: u32,
            epoch: u32,
            content: u64,
            columns: u32,
            rows: u32,
        ) -> Result<(), SessionError> {
            let (ticket, len) = staged(session, bytes);
            session.commit_cached_frame(ticket, len, meta(columns, rows), index, epoch, content)
        }

        fn commit_u16(
            session: &mut Session,
            bytes: &[u8],
            index: u32,
            epoch: u32,
            content: u64,
        ) -> Result<(), SessionError> {
            commit_u16_at(session, bytes, index, epoch, content, SIDE, SIDE)
        }

        fn commit_u16_at(
            session: &mut Session,
            bytes: &[u8],
            index: u32,
            epoch: u32,
            content: u64,
            columns: u32,
            rows: u32,
        ) -> Result<(), SessionError> {
            let (ticket, len) = staged(session, bytes);
            session.commit_cached_frame_u16(ticket, len, meta(columns, rows), index, epoch, content)
        }

        fn cache_u16(
            session: &mut Session,
            bytes: &[u8],
            index: u32,
            epoch: u32,
            content: u64,
        ) -> Result<(), SessionError> {
            let (ticket, len) = staged(session, bytes);
            session.cache_frame_u16(ticket, len, meta(SIDE, SIDE), index, epoch, content)
        }

        fn drawn(session: &mut Session) -> Vec<u8> {
            assert!(session.draw_committed_mono().is_ok());
            session.presented_frame().to_vec()
        }

        fn drawn_rgb(session: &mut Session) -> Vec<u8> {
            assert!(session.draw_committed_rgb().is_ok());
            session.presented_frame().to_vec()
        }

        fn scroll(session: &mut Session, step: i32) {
            let mut bytes = Vec::new();
            bytes.extend_from_slice(&11_u16.to_le_bytes());
            bytes.extend_from_slice(&7_u16.to_le_bytes());
            bytes.extend_from_slice(&4_u32.to_le_bytes());
            bytes.extend_from_slice(&step.to_le_bytes());
            let len = u32::try_from(bytes.len()).unwrap_or(0);
            let (address, ticket) = slot(session, len);
            fill(session, address, &bytes);
            assert_ne!(session.apply_commands(ticket, len), 0);
        }

        /// The cached entry's samples by the cache's own shared handle.
        fn entry(session: &mut Session, index: u32, content: u64) -> CompactSamples {
            entry_at(session, index, content, SIDE, SIDE)
        }

        fn entry_at(
            session: &mut Session,
            index: u32,
            content: u64,
            columns: u32,
            rows: u32,
        ) -> CompactSamples {
            let key = session
                .stack_key_at(index)
                .unwrap_or_else(|| unreachable!("the test installed this key"));
            let source = CommittedSource {
                content: ContentId(content),
                columns,
                rows,
            };
            match session.frames.get(&key, &source) {
                FrameLookup::Hit(frame) => frame.samples_shared(),
                _ => unreachable!("the test just committed this frame"),
            }
        }

        /// The entry's charge, the budget's own figure.
        fn charge(session: &mut Session, index: u32, content: u64) -> usize {
            charge_at(session, index, content, SIDE, SIDE)
        }

        fn charge_at(
            session: &mut Session,
            index: u32,
            content: u64,
            columns: u32,
            rows: u32,
        ) -> usize {
            let key = session
                .stack_key_at(index)
                .unwrap_or_else(|| unreachable!("the test installed this key"));
            let source = CommittedSource {
                content: ContentId(content),
                columns,
                rows,
            };
            match session.frames.get(&key, &source) {
                FrameLookup::Hit(frame) => frame.bytes(),
                _ => unreachable!("the test just committed this frame"),
            }
        }

        /// The plan's eligible frame: every value in the u16 range, cycling
        /// through all of them.
        fn values() -> Vec<u16> {
            (0..PIXELS)
                .map(|index| u16::try_from(index % 65_536).unwrap_or(0))
                .collect()
        }

        fn samples() -> Vec<f32> {
            values().into_iter().map(f32::from).collect()
        }

        fn words() -> Vec<u16> {
            values()
        }

        #[test]
        fn u16_commit_builds_the_same_entry_and_draws_the_same_bytes() {
            let keys = [key(5, 0), key(5, 1)];
            let (mut session, epoch) = cached_session(&keys);
            assert_eq!(session.set_frame_budget(16 * 1024 * 1024), 1);
            let samples = samples();
            let words = words();

            assert_eq!(
                commit_f32(&mut session, &f32_wire(&samples), 0, epoch, 0xa1),
                Ok(())
            );
            let f32_drawn = drawn(&mut session);
            let f32_charge = charge(&mut session, 0, 0xa1);

            scroll(&mut session, 1);
            assert_eq!(
                commit_u16(&mut session, &u16_wire(&words), 1, epoch, 0xb2),
                Ok(())
            );
            let u16_drawn = drawn(&mut session);
            let u16_charge = charge(&mut session, 1, 0xb2);

            // Every byte on screen is identical.
            assert_eq!(f32_drawn, u16_drawn);
            // The budget sees the same charge, because the charge is the sample
            // count and not the wire's own bytes. The samples' one shared
            // holding is not charged, so the figure is the sample bytes alone.
            assert_eq!(f32_charge, u16_charge);
            assert_eq!(f32_charge, PIXELS * core::mem::size_of::<Stored>());
            // The entry built from words is the entry `new_compact` builds from
            // the same samples, word for word.
            let a = entry(&mut session, 0, 0xa1);
            let b = entry(&mut session, 1, 0xb2);
            match (&a, &b) {
                (CompactSamples::U16(a), CompactSamples::U16(b)) => {
                    assert_eq!(a.as_slice(), b.as_slice());
                }
                _ => unreachable!("both entries are the compact one"),
            }
            // The content id is unchanged: the entry answers for it.
            assert!(session.frame_resident(1, epoch, 0xb2, SIDE, SIDE));
        }

        /// F-325. The three-samples-per-pixel form: a 5 by 3 RGB frame's u16
        /// wire and f32 wire commit the same stored samples, draw the same
        /// bytes and charge the same, the shape rule that admits one or three
        /// samples per pixel applied to words as well as f32 slots.
        #[test]
        fn a_three_samples_per_pixel_u16_commit_matches_the_f32_route() {
            const COLUMNS: u32 = 5;
            const ROWS: u32 = 3;
            // COLUMNS * ROWS * 3, written out because a const cannot convert.
            const SAMPLES: usize = 45;
            assert_eq!(u64::from(COLUMNS) * u64::from(ROWS) * 3, 45);

            let keys = [key(5, 0), key(5, 1)];
            let mut session = Session::new(require_viewport(7));
            assert!(
                session
                    .bind_cpu(f64::from(COLUMNS), f64::from(ROWS), 1.0)
                    .is_ok()
            );
            let epoch = install_stack(&mut session, &keys);
            assert_eq!(session.set_frame_budget(16 * 1024 * 1024), 1);

            // Native RGB draws display bytes, so every channel stays in
            // `0..=255`, which is also inside the u16 wire's range.
            let values: Vec<u16> = (0..SAMPLES)
                .map(|index| u16::try_from((index * 37) % 256).unwrap_or(0))
                .collect();
            let samples: Vec<f32> = values.iter().copied().map(f32::from).collect();

            assert_eq!(
                commit_f32_at(
                    &mut session,
                    &f32_wire(&samples),
                    0,
                    epoch,
                    0xa1,
                    COLUMNS,
                    ROWS
                ),
                Ok(())
            );
            let f32_drawn = drawn_rgb(&mut session);
            let f32_stored = session.stored_samples().to_vec();
            let f32_charge = charge_at(&mut session, 0, 0xa1, COLUMNS, ROWS);

            scroll(&mut session, 1);
            assert_eq!(
                commit_u16_at(
                    &mut session,
                    &u16_wire(&values),
                    1,
                    epoch,
                    0xb2,
                    COLUMNS,
                    ROWS
                ),
                Ok(())
            );
            let u16_drawn = drawn_rgb(&mut session);
            let u16_stored = session.stored_samples().to_vec();
            let u16_charge = charge_at(&mut session, 1, 0xb2, COLUMNS, ROWS);

            // The stored samples are the same value, bit for bit.
            assert_eq!(f32_stored.len(), SAMPLES);
            assert_eq!(u16_stored.len(), SAMPLES);
            for (f32_sample, u16_sample) in f32_stored.iter().zip(u16_stored.iter()) {
                assert_eq!(f32_sample.0.to_bits(), u16_sample.0.to_bits());
            }
            // The drawn bytes are identical.
            assert_eq!(f32_drawn, u16_drawn);
            // The charge is the sample count, not the wire's own bytes. The
            // samples' one shared holding is not charged, so the figure is
            // the sample bytes alone, as the sibling test records.
            assert_eq!(f32_charge, u16_charge);
            assert_eq!(f32_charge, SAMPLES * core::mem::size_of::<Stored>());
            // Both entries are the compact form with the same words.
            let a = entry_at(&mut session, 0, 0xa1, COLUMNS, ROWS);
            let b = entry_at(&mut session, 1, 0xb2, COLUMNS, ROWS);
            match (&a, &b) {
                (CompactSamples::U16(a), CompactSamples::U16(b)) => {
                    assert_eq!(a.as_slice(), b.as_slice());
                }
                _ => unreachable!("both entries are the compact one"),
            }
            assert!(session.frame_resident(1, epoch, 0xb2, COLUMNS, ROWS));
        }

        #[test]
        fn a_u16_wire_that_is_not_words_per_pixel_is_refused_and_changes_nothing() {
            let keys = [key(5, 0), key(5, 1)];
            let (mut session, epoch) = cached_session(&keys);
            assert_eq!(session.set_frame_budget(16 * 1024 * 1024), 1);
            let samples = vec![7.0_f32; PIXELS];
            assert_eq!(
                commit_f32(&mut session, &f32_wire(&samples), 0, epoch, 0xa1),
                Ok(())
            );
            let before = drawn(&mut session);

            // The f32 wire's length read as u16 words: twice the pixels.
            let f32_length = vec![0_u8; PIXELS * 4];
            assert_eq!(
                commit_u16(&mut session, &f32_length, 0, epoch, 0xc3),
                Err(SessionError::Shape)
            );
            // One whole word short of one per pixel.
            let short = vec![0_u8; PIXELS * 2 - 2];
            assert_eq!(
                commit_u16(&mut session, &short, 0, epoch, 0xc3),
                Err(SessionError::Shape)
            );
            // An odd length, which is not a whole number of words at all.
            let odd = vec![0_u8; PIXELS * 2 - 1];
            assert_eq!(
                commit_u16(&mut session, &odd, 0, epoch, 0xc3),
                Err(SessionError::Shape)
            );
            // The same three lengths are refused by the prefetch route.
            assert_eq!(
                cache_u16(&mut session, &f32_length, 1, epoch, 0xc3),
                Err(SessionError::Shape)
            );
            // Nothing displayed changed and nothing was cached under the refused
            // content id.
            assert_eq!(drawn(&mut session), before);
            assert!(!session.frame_resident(1, epoch, 0xc3, SIDE, SIDE));
        }

        /// F-325's render-worker timing, ignored by default.
        ///
        /// Run in release with `cargo test --release -p ocelli-wasm --lib --
        /// --ignored --nocapture u16_wire_timing`. Both arms commit the same
        /// eligible 512 by 512 frame `ROUNDS` times at the selected index: the
        /// f32 arm copies the four-byte wire, expands it to `Stored` and runs
        /// `new_compact`'s eligibility pass, the u16 arm copies the half-length
        /// wire, expands each word once and takes the words as the entry. The
        /// medians are one accept and one cache insert, which is the work the
        /// render worker does per frame after the transfer.
        #[test]
        #[ignore = "timing measurement, run explicitly in release"]
        fn u16_wire_timing() {
            use std::time::Instant;

            const ROUNDS: usize = 200;
            let samples = samples();
            let f32_bytes = f32_wire(&samples);
            let u16_bytes = u16_wire(&words());
            let keys = [key(5, 0), key(5, 1)];
            let (mut session, epoch) = cached_session(&keys);
            assert_eq!(session.set_frame_budget(16 * 1024 * 1024), 1);
            let mut f32_ns = Vec::with_capacity(ROUNDS);
            let mut u16_ns = Vec::with_capacity(ROUNDS);
            for _ in 0..ROUNDS {
                let start = Instant::now();
                assert_eq!(commit_f32(&mut session, &f32_bytes, 0, epoch, 0xa1), Ok(()));
                f32_ns.push(start.elapsed().as_nanos());
                let start = Instant::now();
                assert_eq!(commit_u16(&mut session, &u16_bytes, 0, epoch, 0xb2), Ok(()));
                u16_ns.push(start.elapsed().as_nanos());
            }
            f32_ns.sort_unstable();
            u16_ns.sort_unstable();
            let median = |ns: &[u128]| ns.get(ROUNDS / 2).copied().unwrap_or(0);
            println!(
                "512x512 accept and cache: f32 wire {} ns, u16 wire {} ns",
                median(&f32_ns),
                median(&u16_ns)
            );
            // The u16 arm leaves the compact entry the cache holds.
            let entry = entry(&mut session, 0, 0xb2);
            assert!(matches!(entry, CompactSamples::U16(_)));
        }

        #[test]
        fn u16_prefetch_caches_the_same_entry_without_touching_the_display() {
            let keys = [key(5, 0), key(5, 1)];
            let (mut session, epoch) = cached_session(&keys);
            assert_eq!(session.set_frame_budget(16 * 1024 * 1024), 1);
            let samples = samples();
            let words = words();
            assert_eq!(
                commit_f32(&mut session, &f32_wire(&samples), 0, epoch, 0xa1),
                Ok(())
            );
            let before = drawn(&mut session);
            let generation = session.viewport().generation();
            assert_eq!(
                cache_u16(&mut session, &u16_wire(&words), 1, epoch, 0xb2),
                Ok(())
            );
            // The display, the selection and the generation all stay.
            assert_eq!(session.viewport().generation(), generation);
            assert_eq!(drawn(&mut session), before);
            assert!(session.frame_resident(1, epoch, 0xb2, SIDE, SIDE));
            let a = entry(&mut session, 0, 0xa1);
            let b = entry(&mut session, 1, 0xb2);
            match (&a, &b) {
                (CompactSamples::U16(a), CompactSamples::U16(b)) => {
                    assert_eq!(a.as_slice(), b.as_slice());
                }
                _ => unreachable!("both entries are the compact one"),
            }
            assert_eq!(charge(&mut session, 0, 0xa1), charge(&mut session, 1, 0xb2));
        }

        /// F-325. A non-square u16 prefetch is kept at columns by rows, the
        /// order the residency query and the resident show name it in, so a
        /// 3 by 2 frame is resident as 3 by 2 and not as 2 by 3.
        #[test]
        fn a_non_square_u16_prefetch_is_resident_in_columns_by_rows() {
            let keys = [key(5, 0), key(5, 1)];
            let (mut session, epoch) = cached_session(&keys);
            assert_eq!(session.set_frame_budget(16 * 1024 * 1024), 1);
            let words: Vec<u16> = (1..=6).collect();
            let (ticket, len) = staged(&mut session, &u16_wire(&words));
            assert_eq!(
                session.cache_frame_u16(ticket, len, meta(3, 2), 1, epoch, 0xd4),
                Ok(())
            );
            assert!(session.frame_resident(1, epoch, 0xd4, 3, 2));
            assert!(!session.frame_resident(1, epoch, 0xd4, 2, 3));
        }

        /// F-325. A same-content same-extent `cache_frame_u16` of the
        /// displayed frame keeps the entry's mask, so the resident show
        /// restores it and the draw still writes the overlay maximum where the
        /// mask sets a bit. The two prefetch forms share one body, so this is
        /// F-324's carry reaching the u16 arm. Without the carry the insert is
        /// maskless and the resident show draws the chain's bytes instead.
        ///
        /// Gated like F-324's f32 mirror, AC5: the video build compiles the
        /// mask restore out of the show, because no session in that build ever
        /// holds one.
        #[test]
        #[cfg(not(feature = "video-worker"))]
        fn cache_frame_u16_keeps_the_resident_frames_mask_on_a_same_content_recache() {
            let (mut session, epoch) = cached_session(&[key(5, 0)]);
            assert_eq!(session.set_frame_budget(16 * 1024 * 1024), 1);
            apply_spread_window(&mut session);
            let wire = u16_wire(&words());
            assert_eq!(commit_u16(&mut session, &wire, 0, epoch, 0xa1), Ok(()));
            let unmasked = drawn(&mut session);

            let mask = overlay_wire();
            assert_eq!(accept_mask_wire(&mut session, 0, epoch, 0xa1, &mask), Ok(1));
            let masked = drawn(&mut session);
            assert_ne!(masked, unmasked, "the mask moves drawn bytes");
            let used = charge(&mut session, 0, 0xa1);

            assert_eq!(cache_u16(&mut session, &wire, 0, epoch, 0xa1), Ok(()));
            assert_eq!(
                charge(&mut session, 0, 0xa1),
                used,
                "the kept mask is still charged"
            );
            assert_eq!(session.show_resident(0, epoch, 0xa1, SIDE, SIDE), Ok(1));
            assert_eq!(
                drawn(&mut session),
                masked,
                "the u16 re-cache kept the resident mask"
            );
        }

        /// F-325. The same for the frame's own VOI LUT item: a same-content
        /// same-extent `cache_frame_u16` keeps it, so the resident show
        /// installs it and the draw maps the stored words through the entries'
        /// low bytes instead of the window.
        #[test]
        fn cache_frame_u16_keeps_the_resident_frames_voi_lut_on_a_same_content_recache() {
            let (mut session, epoch) = cached_session(&[key(5, 0)]);
            assert_eq!(session.set_frame_budget(16 * 1024 * 1024), 1);
            apply_spread_window(&mut session);
            let wire = u16_wire(&words());
            assert_eq!(commit_u16(&mut session, &wire, 0, epoch, 0xa1), Ok(()));
            let windowed = drawn(&mut session);

            let voi = spread_voi_wire();
            assert_eq!(accept_voi_wire(&mut session, 0, epoch, 0xa1, &voi), Ok(1));
            let tabulated = drawn(&mut session);
            assert_ne!(tabulated, windowed, "the table moves drawn bytes");
            let used = charge(&mut session, 0, 0xa1);

            assert_eq!(cache_u16(&mut session, &wire, 0, epoch, 0xa1), Ok(()));
            assert_eq!(
                charge(&mut session, 0, 0xa1),
                used,
                "the kept table is still charged"
            );
            assert_eq!(session.show_resident(0, epoch, 0xa1, SIDE, SIDE), Ok(1));
            assert_eq!(
                drawn(&mut session),
                tabulated,
                "the u16 re-cache kept the resident VOI LUT item"
            );
        }

        /// The window the discriminating shapes use: LINEAR, centre 32,767.5
        /// and width 65,535 over the identity rescale.
        ///
        /// The chain's own bounds are then 0 and 65,534, so every one of the
        /// frame's 65,536 values lands on the 0 to 255 output ramp instead of
        /// clamping at its top. Only the value 65,535, which the window's
        /// upper bound excludes, clamps. A window whose ramp is the whole
        /// stored range is the stage 2 the VOI LUT item replaces.
        fn apply_spread_window(session: &mut Session) {
            use ocelli_viewport::boundary::{COLORMAP_GREY, KIND_SET_COLORMAP, KIND_SET_WINDOW};
            for (kind, payload) in [
                (KIND_SET_COLORMAP, vec![COLORMAP_GREY]),
                (KIND_SET_WINDOW, {
                    let mut payload = Vec::new();
                    payload.extend_from_slice(&32_767.5_f64.to_le_bytes());
                    payload.extend_from_slice(&65_535.0_f64.to_le_bytes());
                    payload.push(0_u8);
                    payload
                }),
            ] {
                let bytes = super::command_bytes(kind, &payload);
                let len = u32::try_from(bytes.len()).unwrap_or(0);
                let (address, ticket) = slot(session, len);
                fill(session, address, &bytes);
                assert_ne!(session.apply_commands(ticket, len), 0);
            }
        }

        /// A `SIDE` by `SIDE` overlay mask whose set bits alternate by byte,
        /// so half the pixels take the mask byte and half draw the chain.
        /// The overlay display is the raw P-value `0xFFFF`, whose consumer
        /// scale is exactly the byte 255.
        fn overlay_wire() -> Vec<u8> {
            let plane = PIXELS.div_ceil(8);
            let bits: Vec<u8> = (0..plane)
                .map(|index| if index % 2 == 0 { 0x55 } else { 0xAA })
                .collect();
            let mask = PresentationMask::new(
                SIDE,
                SIDE,
                Some(bits.into_boxed_slice()),
                None,
                MaskDisplay::PValue(0xFFFF),
                None,
            )
            .unwrap_or_else(|_| unreachable!("the SIDE by SIDE mask builds"));
            let mut wire = Vec::new();
            mask.encode(&mut wire);
            wire
        }

        /// A 65,536-entry 8-bit VOI LUT whose entry is the input's low byte,
        /// first mapped at 0, declared in DICOM's zero-means-65,536 form.
        ///
        /// A monotone table cannot move a drawn byte for a one-unit change of
        /// a 16-bit input: 65,536 inputs share 256 output bytes, so a step of
        /// one is a quarter of a ramp step. This table is not monotone, and
        /// that is the point: entry `v` is `v % 256`, so every sample lands in
        /// the table's full 0 to 255 output range and a one-unit change moves
        /// the drawn byte by one. It is a legal item, because
        /// `LutDescriptor::new` validates range and integrality and not
        /// monotonicity, PS3.3 C.11.2.1.1.
        fn spread_voi_wire() -> Vec<u8> {
            const ENTRIES: u32 = 65_536;
            let mut wire = Vec::new();
            for field in [0_u32, 0, 8, ENTRIES] {
                wire.extend_from_slice(&field.to_le_bytes());
            }
            for value in 0..ENTRIES {
                let entry = f32::from(u16::try_from(value % 256).unwrap_or(0));
                wire.extend_from_slice(&entry.to_le_bytes());
            }
            wire
        }

        /// Bind a device larger than the source and fit the image to it.
        ///
        /// The device is 640 by 640 for the 512 by 512 source, so the fit
        /// scale is 1.25 and no linear footprint's fraction is zero. The
        /// column and row fractions differ at a pixel whose column and row
        /// differ, so the linear blend's two neighbour weights differ too and
        /// a swapped neighbour corner moves a byte.
        fn bind_interpolating(session: &mut Session) {
            use ocelli_viewport::boundary::KIND_FIT;
            assert!(session.bind_cpu(640.0, 640.0, 1.0).is_ok());
            let mut payload = Vec::new();
            payload.extend_from_slice(&640.0_f64.to_le_bytes());
            payload.extend_from_slice(&640.0_f64.to_le_bytes());
            payload.extend_from_slice(&SIDE.to_le_bytes());
            payload.extend_from_slice(&SIDE.to_le_bytes());
            let bytes = super::command_bytes(KIND_FIT, &payload);
            let len = u32::try_from(bytes.len()).unwrap_or(0);
            let (address, ticket) = slot(session, len);
            fill(session, address, &bytes);
            assert_ne!(session.apply_commands(ticket, len), 0);
        }

        /// Whether every sample in `samples` is the exact `value`.
        ///
        /// Bit equality rather than `==`, so the answer cannot depend on a
        /// float comparison's lint or on `-0.0`'s sign.
        fn all_are(samples: &[Stored], value: f32) -> bool {
            samples
                .iter()
                .all(|sample| sample.0.to_bits() == value.to_bits())
        }

        /// Whether two decoded planes hold the same bits, sample for sample.
        ///
        /// `Stored` has no value equality, and bit equality is the claim: the
        /// compact arm's `f32::from(word)` is the same `f32` the f32 wire
        /// carried, so no `-0.0` or rounding tolerance can differ.
        fn same_samples(left: &[Stored], right: &[Stored]) -> bool {
            left.len() == right.len()
                && left
                    .iter()
                    .zip(right.iter())
                    .all(|(a, b)| a.0.to_bits() == b.0.to_bits())
        }

        /// Accept `wire` as the displayed frame's mask under the enabled flag.
        fn accept_mask_wire(
            session: &mut Session,
            index: u32,
            epoch: u32,
            content: u64,
            wire: &[u8],
        ) -> Result<u32, SessionError> {
            let len = u32::try_from(wire.len()).unwrap_or(0);
            let (address, ticket) = slot(session, len);
            fill(session, address, wire);
            session.accept_presentation_mask(ticket, len, true, index, epoch, content)
        }

        /// Install `wire` as the displayed frame's VOI LUT item.
        fn accept_voi_wire(
            session: &mut Session,
            index: u32,
            epoch: u32,
            content: u64,
            wire: &[u8],
        ) -> Result<u32, SessionError> {
            let len = u32::try_from(wire.len()).unwrap_or(0);
            let (address, ticket) = slot(session, len);
            fill(session, address, wire);
            session.accept_voi_lut(ticket, len, true, index, epoch, content)
        }

        /// The cold u16 commit's display and its cache entry are one handle,
        /// so the cold path holds one copy of the samples rather than two.
        #[test]
        fn the_cold_u16_commit_shares_one_handle_with_its_cache_entry() {
            let (mut session, epoch) = cached_session(&[key(5, 0)]);
            assert_eq!(session.set_frame_budget(16 * 1024 * 1024), 1);
            assert_eq!(
                commit_u16(&mut session, &u16_wire(&words()), 0, epoch, 0xb2),
                Ok(())
            );
            let cached = entry(&mut session, 0, 0xb2);
            let shared = matches!(
                (&session.displayed, &cached),
                (Some(CompactSamples::U16(shown)), CompactSamples::U16(held))
                    if std::rc::Rc::ptr_eq(shown, held)
            );
            assert!(shared, "the display and the entry hold separate copies");
        }

        /// The cold u16 commit draws every byte the f32 commit draws.
        ///
        /// The u16 commit shares the cache entry's compact handle with the
        /// display, so its draw reads `MonoSource::Compact` and never
        /// materializes the decoded plane. The f32 commit leaves its plane in
        /// `stored_samples` and draws `MonoSource::Stored`.
        ///
        /// The shapes are chosen to be discriminating, not merely equal. The
        /// frame cycles through every `u16` value, the window spreads all of
        /// them across the 0 to 255 ramp instead of clamping them away, and
        /// the VOI LUT's entry is the input's low byte, so under that item a
        /// one-unit difference in any sample moves a presented byte. The
        /// device is 640 by 640 for the 512 by 512 source with the image fitted
        /// to it, so every linear footprint's fraction is non-zero and the
        /// blend really reads four corners. The four shapes are nearest and
        /// linear, each with and without a mask and with and without a VOI LUT
        /// item.
        ///
        /// The drawn bytes are the whole frame's, and the stored plane is
        /// compared beside them, bit for bit. The draw exposes no pre-window
        /// raster, so the plane is the finest differential comparison there
        /// is: a one-unit difference the window's ramp cannot show at byte
        /// resolution is still a difference here. The two unmasked VOI shapes
        /// are also pinned against the reference blend kernel, because both
        /// arms share `BlendWeights` and an arm-to-arm comparison cannot see a
        /// defect in it.
        #[test]
        fn the_cold_u16_commit_draws_every_f32_commit_byte() {
            let f32_bytes = f32_wire(&samples());
            let u16_bytes = u16_wire(&words());
            let mask = overlay_wire();
            let voi = spread_voi_wire();
            for mode in [0_u32, 1_u32] {
                for masked in [false, true] {
                    for voi_lut in [false, true] {
                        let label = format!("mode {mode} masked {masked} voi {voi_lut}");
                        let mut expected = Vec::new();
                        let mut expected_samples: Vec<Stored> = Vec::new();
                        for compact in [false, true] {
                            let (mut session, epoch) = cached_session(&[key(5, 0)]);
                            assert_eq!(session.set_frame_budget(16 * 1024 * 1024), 1);
                            bind_interpolating(&mut session);
                            apply_spread_window(&mut session);
                            assert!(session.set_interpolation(mode).is_ok(), "{label}");
                            let content = if compact { 0xb2 } else { 0xa1 };
                            let committed = if compact {
                                commit_u16(&mut session, &u16_bytes, 0, epoch, content)
                            } else {
                                commit_f32(&mut session, &f32_bytes, 0, epoch, content)
                            };
                            assert_eq!(committed, Ok(()), "{label}");
                            if compact {
                                // The commit shared the entry's handle with
                                // the display and left no plane behind, so
                                // the draw cannot read `Stored`.
                                assert!(
                                    matches!(session.displayed, Some(CompactSamples::U16(_))),
                                    "{label}: the compact handle is displayed"
                                );
                                assert!(
                                    session.stored_plane_buffer().is_none(),
                                    "{label}: the u16 commit left no plane"
                                );
                            } else {
                                assert!(
                                    session.displayed.is_none(),
                                    "{label}: the f32 commit displays its plane"
                                );
                            }
                            if masked {
                                assert_eq!(
                                    accept_mask_wire(&mut session, 0, epoch, content, &mask),
                                    Ok(1),
                                    "{label}"
                                );
                            }
                            if voi_lut {
                                assert_eq!(
                                    accept_voi_wire(&mut session, 0, epoch, content, &voi),
                                    Ok(1),
                                    "{label}"
                                );
                            }
                            let drawn = drawn(&mut session);
                            if compact {
                                assert_eq!(drawn, expected, "{label}: the u16 commit");
                                assert!(
                                    same_samples(session.stored_samples(), &expected_samples),
                                    "{label}: the stored plane"
                                );
                            } else {
                                expected = drawn;
                                expected_samples = session.stored_samples().to_vec();
                            }
                            if voi_lut && !masked {
                                assert_reference_bytes(&session, &label);
                            }
                        }
                    }
                }
            }
        }

        /// The byte the Grey preset writes for one display value when a VOI
        /// LUT item is installed.
        ///
        /// `PresetAddress::rgba`'s non-ramp address is `display_index` of the
        /// declared-range-scaled display, and an 8-bit item's declared maximum
        /// is 255, so the scale is one. `display_index` is round half up: the
        /// largest index whose `f32` is at or below `display + 0.5`, clamped to
        /// the table's last index. The Grey preset's texel is that index in
        /// every channel.
        fn voi_display_byte(display: f32) -> u8 {
            if !display.is_finite() || display <= 0.0 {
                return 0;
            }
            let rounded = display + 0.5;
            let mut byte = 0_u8;
            for candidate in 0..=255_u8 {
                if f32::from(candidate) <= rounded {
                    byte = candidate;
                } else {
                    break;
                }
            }
            byte
        }

        /// Pin a few drawn bytes against the reference blend kernel.
        ///
        /// Both arms blend through `BlendWeights`, so an arm-to-arm comparison
        /// cannot see a defect in it. `CpuRaster::display_at` runs
        /// `blend_points`, the reference kernel the fast draw must reproduce,
        /// over the decoded plane. The pixels are interior ones the fit maps to
        /// fractional footprints, plus the corner the fit leaves outside, whose
        /// drawn byte is the opaque black of `OPAQUE_BLACK`.
        fn assert_reference_bytes(session: &Session, label: &str) {
            let target = session.cpu_device().unwrap_or([0, 0]);
            let view = *session.viewport().view();
            let presentation = session.viewport().presentation();
            let plane = session.stored_samples();
            let Some(raster) = session.cpu.as_ref() else {
                unreachable!("the test bound the raster")
            };
            let presented = session.presented_frame();
            for (x, y) in [(0_u32, 0_u32), (1, 1), (200, 300), (300, 200), (319, 320)] {
                let display =
                    raster.display_at(&view, presentation, plane, [SIDE, SIDE], target, [x, y]);
                let expected = match display {
                    Ok(Some(value)) => voi_display_byte(value),
                    Ok(None) => 0,
                    Err(_) => unreachable!("the reference draw accepts the decoded plane"),
                };
                let offset = usize::try_from(y)
                    .unwrap_or(0)
                    .saturating_mul(usize::try_from(target[0]).unwrap_or(0))
                    .saturating_add(usize::try_from(x).unwrap_or(0))
                    .saturating_mul(4);
                let drawn = presented.get(offset).copied().unwrap_or(u8::MAX);
                assert_eq!(drawn, expected, "{label}: the reference byte at ({x}, {y})");
            }
        }

        /// A u16 commit must not leave the previous frame's plane where a
        /// shared-borrow read can answer it.
        ///
        /// Frame A is a committed f32 plane, materialised by the first read,
        /// so the once-cell holds it. Frame B replaces the displayed commit
        /// under the same key from a u16 wire, and `remember_u16_frame` has to
        /// take A's plane out of the cell. If it does not, the cell is still
        /// set and [`Session::stored_samples`] answers A's values for B.
        #[test]
        fn a_u16_commit_clears_the_stale_plane_a_reader_would_answer() {
            let (mut session, epoch) = cached_session(&[key(5, 0)]);
            assert_eq!(session.set_frame_budget(16 * 1024 * 1024), 1);
            let a = vec![10.0_f32; PIXELS];
            assert_eq!(
                commit_f32(&mut session, &f32_wire(&a), 0, epoch, 0xa1),
                Ok(())
            );
            // The first read materialises A's plane into the once-cell.
            assert!(all_are(session.stored_samples(), 10.0));
            assert!(session.stored_plane_buffer().is_some());

            // Frame B is displayed under the same key from a u16 wire.
            let b = vec![20_u16; PIXELS];
            assert_eq!(
                commit_u16(&mut session, &u16_wire(&b), 0, epoch, 0xb2),
                Ok(())
            );
            // A shared-borrow read answers B and not the stale A: the commit
            // took A's plane out of the once-cell before the read could serve
            // it, so the read materialises B's plane.
            assert!(all_are(session.stored_samples(), 20.0));
            // The taken plane is kept in the spare buffer rather than dropped,
            // which is the stash the guard performs.
            assert!(session.spare_plane_capacity() >= PIXELS);
        }

        /// A u16 commit after an RGB draw draws B, never A's stale plane.
        ///
        /// The RGB route materialises A's plane through the draw path, not
        /// the shared-borrow reader. The u16 commit must stash that plane
        /// cleared, or the next RGB draw takes it back non-empty and draws
        /// A's samples for B.
        #[test]
        fn a_u16_commit_after_an_rgb_draw_never_draws_the_stale_plane() {
            let a = colour_samples();
            let b: Vec<u16> = colour_values()
                .into_iter()
                .map(|value| 255 - value)
                .collect();
            let (mut expected_session, expected_epoch) = cached_session(&[key(5, 0)]);
            assert_eq!(expected_session.set_frame_budget(16 * 1024 * 1024), 1);
            assert_eq!(
                commit_u16(
                    &mut expected_session,
                    &u16_wire(&b),
                    0,
                    expected_epoch,
                    0xb2
                ),
                Ok(())
            );
            let expected = rgb_drawn(&mut expected_session);

            let (mut session, epoch) = cached_session(&[key(5, 0)]);
            assert_eq!(session.set_frame_budget(16 * 1024 * 1024), 1);
            assert_eq!(
                commit_f32(&mut session, &f32_wire(&a), 0, epoch, 0xa1),
                Ok(())
            );
            let first = rgb_drawn(&mut session);
            assert_ne!(first, expected, "the two frames draw differently");
            assert_eq!(
                commit_u16(&mut session, &u16_wire(&b), 0, epoch, 0xb2),
                Ok(())
            );
            assert_eq!(
                rgb_drawn(&mut session),
                expected,
                "the stale plane answered the draw"
            );
        }

        /// Three samples per pixel in 0 to 255, the colour routes' own ramp.
        ///
        /// The RGB and converted routes map a channel through the identity
        /// window and clip at 255, so a frame of the whole `u16` range would
        /// clamp almost every byte and compare equal by clamping. This frame
        /// spreads the bytes over the ramp instead.
        fn colour_values() -> Vec<u16> {
            (0..PIXELS * 3)
                .map(|index| u16::try_from(index % 256).unwrap_or(0))
                .collect()
        }

        fn colour_samples() -> Vec<f32> {
            colour_values().into_iter().map(f32::from).collect()
        }

        /// The video owner's session with the same stack and raster.
        ///
        /// The converted route refuses a viewport that is not the video
        /// constructor's, so this is `open_video`'s session and not
        /// `require_viewport`'s.
        fn video_cached_session(keys: &[FrameKey]) -> (Session, u32) {
            let mut session =
                Session::open_video(7).unwrap_or_else(|_| unreachable!("the video owner opens"));
            assert!(session.viewport().is_video());
            assert!(
                session
                    .bind_cpu(f64::from(SIDE), f64::from(SIDE), 1.0)
                    .is_ok()
            );
            let epoch = install_stack(&mut session, keys);
            (session, epoch)
        }

        /// The RGB route's presented bytes.
        fn rgb_drawn(session: &mut Session) -> Vec<u8> {
            assert!(session.draw_committed_rgb().is_ok());
            session.presented_frame().to_vec()
        }

        /// The converted video route's presented bytes.
        fn converted_drawn(session: &mut Session) -> Vec<u8> {
            assert!(session.draw_committed_video().is_ok());
            session.presented_frame().to_vec()
        }

        /// A cold u16 commit answers the same decoded plane and the same
        /// wire bytes as the f32 commit.
        ///
        /// `stored_samples` materializes the compact handle on first use and
        /// `last_frame` answers from that plane's own byte view, so both
        /// shared-borrow readers see the f32 commit's own values.
        #[test]
        fn the_cold_u16_commit_answers_the_same_stored_samples_and_last_frame() {
            let f32_bytes = f32_wire(&samples());
            let u16_bytes = u16_wire(&words());
            let (mut f32_session, f32_epoch) = cached_session(&[key(5, 0)]);
            assert_eq!(f32_session.set_frame_budget(16 * 1024 * 1024), 1);
            assert_eq!(
                commit_f32(&mut f32_session, &f32_bytes, 0, f32_epoch, 0xa1),
                Ok(())
            );
            let (mut u16_session, u16_epoch) = cached_session(&[key(5, 0)]);
            assert_eq!(u16_session.set_frame_budget(16 * 1024 * 1024), 1);
            assert_eq!(
                commit_u16(&mut u16_session, &u16_bytes, 0, u16_epoch, 0xb2),
                Ok(())
            );

            assert!(
                same_samples(u16_session.stored_samples(), f32_session.stored_samples()),
                "the compact plane is not the f32 plane"
            );
            assert_eq!(u16_session.last_frame(), f32_session.last_frame());
            assert_eq!(u16_session.last_frame(), f32_bytes.as_slice());
        }

        /// A cold u16 commit draws the same RGB and converted bytes as the
        /// f32 commit.
        ///
        /// Both colour routes read `Stored`, so the compact handle is
        /// materialized into `spare_plane`'s capacity before the draw. The
        /// bytes are compared frame for frame, and the frame's channels spread
        /// over the ramp so a wrong sample moves a byte.
        #[test]
        fn the_cold_u16_commit_draws_the_same_rgb_and_converted_bytes() {
            let f32_bytes = f32_wire(&colour_samples());
            let u16_bytes = u16_wire(&colour_values());
            for converted in [false, true] {
                let label = if converted { "converted" } else { "rgb" };
                let mut expected = Vec::new();
                for compact in [false, true] {
                    let (mut session, epoch) = if converted {
                        video_cached_session(&[key(5, 0)])
                    } else {
                        cached_session(&[key(5, 0)])
                    };
                    assert_eq!(session.set_frame_budget(16 * 1024 * 1024), 1);
                    let content = if compact { 0xb2 } else { 0xa1 };
                    let committed = if compact {
                        commit_u16(&mut session, &u16_bytes, 0, epoch, content)
                    } else {
                        commit_f32(&mut session, &f32_bytes, 0, epoch, content)
                    };
                    assert_eq!(committed, Ok(()), "{label}");
                    let drawn = if converted {
                        converted_drawn(&mut session)
                    } else {
                        rgb_drawn(&mut session)
                    };
                    if compact {
                        assert_eq!(drawn, expected, "{label}: the u16 commit");
                    } else {
                        expected = drawn;
                    }
                }
            }
        }
    }
}
