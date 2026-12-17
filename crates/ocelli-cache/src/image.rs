//! The decoded tier's value type, its cache, and the events an insert or a
//! release emits.
//!
//! HLD section 8: "Decoded frames sit in an LRU sized by the caller." F-031
//! built the `Lru` and deviation D-24 widened its return to `Admission`, so the
//! three outcomes stay distinguishable. This module is the caller section 20
//! means: it converts an `Admission` into one `CacheEvent` per outcome, a
//! release into `Released`, and it encodes an event into section 17.3's
//! 48-byte envelope.
//!
//! **No ring is built here and nothing reaches JavaScript.** Section 17.3's
//! ring is F-101 in S16. This story stops at the tested encoding, which the
//! S12 design round decided for F-032 and F-034 together.
//!
//! F-035 adds [`HandoffMeta`] beside [`FrameKey`]. It carries the frame
//! identity and the sample length of a section 24 transfer, and no samples.
//!
//! F-224 adds the decoded tier's validity check. Each held frame carries the
//! [`ContentId`] of the bytes it was decoded from, and a lookup answers only
//! when that identity, the description and the plane match what the caller
//! presents.
//!
//! F-231 adds the committed tier beside it. [`CommittedFrame`] is what the
//! wasm session caches: columns, rows and stored samples, with no
//! description and no plane, because the session never receives them.
//! [`ImageCache`] is generic over the value and the two tiers share the
//! `Lru`, the events and the stale rule.
//!
//! F-279 makes [`DecodedFrame::new`] checked. A frame whose sample buffer
//! disagrees with its description, whose description admits no frame at all,
//! or whose plane contradicts the description's grid is refused with
//! [`ShapeError`] before any admission, and the caller's buffer comes back
//! in [`ShapeRejection`], because section 20's rule is that a caller's
//! buffer is not thrown away.

use alloc::rc::Rc;
use alloc::vec::Vec;

use bytemuck::{Pod, Zeroable};
use ocelli_core::Stored;
use ocelli_pixel::{
    ImageDimensions, ImagePlane, LutDescriptor, PixelError, PresentationMask,
    StoredPixelDescription,
};

use crate::lru::{Budgeted, Lru};
use crate::tier::{CacheTier, Pressure};

/// A series identity inside a `FrameKey`.
///
/// A `u64` rather than a `SeriesInstanceUID` string, because `FrameKey` is
/// `Ord` for the `BTreeMap` `Lru` is built on and a per-frame string comparison
/// on the decode path is a cost with no reader. Assigning an id to a UID
/// belongs to whoever owns a study, which is not this crate.
///
/// `#[repr(transparent)]` keeps this one `u64` in [`HandoffMeta`]'s C layout.
#[repr(transparent)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SeriesId(pub u64);

/// One frame's identity, which is what makes an eviction reportable.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FrameKey {
    /// The series the frame belongs to.
    pub series: SeriesId,
    /// The instance number within the series.
    pub instance: u32,
    /// The frame number within the instance.
    pub frame: u32,
}

impl FrameKey {
    /// Assemble a frame identity.
    pub const fn new(series: SeriesId, instance: u32, frame: u32) -> Self {
        Self {
            series,
            instance,
            frame,
        }
    }
}

/// The identity of the bytes one frame was decoded from.
///
/// FNV-1a 64 over the length-prefixed SOP Instance UID, the transfer syntax
/// UID and the encoded bytes, in that order, each length a little-endian
/// `u64`. The UID is in the input because WADO-RS frame retrieval returns
/// pixel bytes with no UID in them, and the transfer syntax because the same
/// bytes decode differently under two syntaxes. The length prefixes make the
/// field boundaries unambiguous. The prime is odd, so every fold step is a
/// bijection of `u64` and a change confined to one byte position always
/// changes the value.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ContentId(pub u64);

impl ContentId {
    /// The FNV-1a 64 offset basis, the state before the first byte.
    pub const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
    /// The FNV-1a 64 prime.
    pub const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

    /// Hash the three fields with their lengths prefixed.
    ///
    /// A length that does not fit `u64` cannot occur on any target this
    /// crate builds, and the saturating fallback keeps that impossible case
    /// a value rather than a panic.
    #[must_use]
    pub fn of(sop_instance_uid: &[u8], transfer_syntax_uid: &[u8], encoded: &[u8]) -> Self {
        let mut hash = Self::FNV_OFFSET_BASIS;
        for field in [sop_instance_uid, transfer_syntax_uid, encoded] {
            let len = u64::try_from(field.len()).unwrap_or(u64::MAX);
            hash = fold(hash, &len.to_le_bytes());
            hash = fold(hash, field);
        }
        Self(hash)
    }
}

/// Fold `bytes` into `hash` one byte at a time, FNV-1a: `(hash XOR byte) *
/// prime`, wrapping. This is the primitive [`ContentId::of`] composes and
/// what the reference vectors in the tests below are written against.
fn fold(mut hash: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        hash = (hash ^ u64::from(*byte)).wrapping_mul(ContentId::FNV_PRIME);
    }
    hash
}

/// Identity and sample length for one section 24 transfer.
///
/// `FrameKey` is the identity. `bytes` is the sample length the transferred
/// buffer must match. The samples stay in that buffer. This value has no heap.
///
/// `#[repr(C)]` puts `series` at 0, `instance` at 8, `frame` at 12 and `bytes`
/// at 16. [`Self::to_le_bytes`] is the wire image. Little-endian is section
/// 17.1's rule, not an assumption about the host.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HandoffMeta {
    /// The series the frame belongs to.
    pub series: SeriesId,
    /// The instance number within the series.
    pub instance: u32,
    /// The frame number within the instance.
    pub frame: u32,
    /// The sample length the transfer must match. Not the samples.
    pub bytes: u64,
}

/// A transferred buffer whose length is not the length [`HandoffMeta`] declared.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandoffError {
    /// `buffer.len()` is not `expected`. `actual` is that length as `u64`.
    Length { expected: u64, actual: u64 },
}

/// Why a `DecodedFrame` was refused, with the caller's buffer returned.
///
/// HLD section 20's rule is that a caller's buffer is not thrown away, so the
/// samples move back out unmodified for reuse.
#[derive(Debug, PartialEq, Eq)]
pub struct ShapeRejection {
    /// What refused the frame.
    pub error: ShapeError,
    /// The buffer the caller passed, returned unmodified.
    pub samples: Vec<u8>,
}

/// One refusal reason of [`DecodedFrame::new`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShapeError {
    /// The sample buffer is not the length the description implies.
    Length {
        /// The description's sample count times its container bytes.
        expected: usize,
        /// The length of the buffer the caller passed.
        actual: usize,
    },
    /// The description admits no frame at all, so no buffer can agree
    /// with it: an odd column count on a subsampled layout, PS3.3
    /// C.7.6.3.1.2, or a count or container multiply above `usize`.
    Description(PixelError),
    /// The plane's dimensions do not name the description's grid.
    PlaneDimensions {
        /// The description's rows and columns.
        expected: ImageDimensions,
        /// The plane's rows and columns.
        actual: ImageDimensions,
    },
}

impl HandoffMeta {
    /// Wire length of [`Self::to_le_bytes`].
    pub const BYTES: usize = 24;

    /// Assemble a handoff from the frame identity and its sample length.
    #[must_use]
    pub const fn new(series: SeriesId, instance: u32, frame: u32, bytes: u64) -> Self {
        Self {
            series,
            instance,
            frame,
            bytes,
        }
    }

    /// The frame identity. The sample length is not part of it.
    #[must_use]
    pub const fn key(self) -> FrameKey {
        FrameKey::new(self.series, self.instance, self.frame)
    }

    /// The 24-byte little-endian image of the four fields.
    #[must_use]
    pub const fn to_le_bytes(self) -> [u8; Self::BYTES] {
        let [s0, s1, s2, s3, s4, s5, s6, s7] = self.series.0.to_le_bytes();
        let [i0, i1, i2, i3] = self.instance.to_le_bytes();
        let [f0, f1, f2, f3] = self.frame.to_le_bytes();
        let [b0, b1, b2, b3, b4, b5, b6, b7] = self.bytes.to_le_bytes();
        [
            s0, s1, s2, s3, s4, s5, s6, s7, i0, i1, i2, i3, f0, f1, f2, f3, b0, b1, b2, b3, b4, b5,
            b6, b7,
        ]
    }

    /// Read the image [`Self::to_le_bytes`] wrote.
    #[must_use]
    pub const fn from_le_bytes(raw: [u8; Self::BYTES]) -> Self {
        let [
            s0,
            s1,
            s2,
            s3,
            s4,
            s5,
            s6,
            s7,
            i0,
            i1,
            i2,
            i3,
            f0,
            f1,
            f2,
            f3,
            b0,
            b1,
            b2,
            b3,
            b4,
            b5,
            b6,
            b7,
        ] = raw;
        Self {
            series: SeriesId(u64::from_le_bytes([s0, s1, s2, s3, s4, s5, s6, s7])),
            instance: u32::from_le_bytes([i0, i1, i2, i3]),
            frame: u32::from_le_bytes([f0, f1, f2, f3]),
            bytes: u64::from_le_bytes([b0, b1, b2, b3, b4, b5, b6, b7]),
        }
    }

    /// Refuse a buffer whose length is not [`Self::bytes`].
    ///
    /// The samples stay in `buffer`. This value does not copy them.
    ///
    /// # Errors
    ///
    /// [`HandoffError::Length`] when the lengths disagree. A `bytes` value
    /// that does not fit in `usize` disagrees with every buffer.
    pub fn check_buffer(self, buffer: &[u8]) -> Result<(), HandoffError> {
        let same = match usize::try_from(self.bytes) {
            Ok(expected) => expected == buffer.len(),
            Err(_too_wide) => false,
        };
        if same {
            return Ok(());
        }
        let actual = u64::try_from(buffer.len()).unwrap_or(u64::MAX);
        Err(HandoffError::Length {
            expected: self.bytes,
            actual,
        })
    }
}

/// One decoded frame, the decoded tier's value type.
///
/// `bytes` is the sample buffer length and not a computed
/// `rows * columns * bytes_per_pixel`, because the buffer is the allocation.
/// F-279 makes the constructor refuse a buffer that disagrees with the
/// description or a plane that disagrees with the description's grid, so a
/// held frame can no longer contradict the metadata it was admitted under.
#[derive(Clone, Debug, PartialEq)]
pub struct DecodedFrame {
    description: StoredPixelDescription,
    plane: ImagePlane,
    samples: Vec<u8>,
}

impl DecodedFrame {
    /// Assemble one decoded frame from its description, plane and samples.
    ///
    /// The checks run in this order, F-279's N5: the description's sample
    /// count first, because the expected length derives from it and it
    /// refuses a description that admits no frame at all before any
    /// comparison, then the container-byte multiply, then the exact buffer
    /// length, then the plane's dimensions.
    ///
    /// # Errors
    ///
    /// [`ShapeError::Description`] when `sample_count` refuses the layout, an
    /// odd column count on a subsampled layout or a count above `usize`, or
    /// when the container-byte multiply overflows `usize`.
    /// [`ShapeError::Length`] when the buffer is not the description's byte
    /// length. [`ShapeError::PlaneDimensions`] when the plane's grid differs
    /// from the description's. [`ShapeRejection::samples`] is the caller's
    /// own buffer in every refusal, returned unmodified for reuse.
    pub fn new(
        description: StoredPixelDescription,
        plane: ImagePlane,
        samples: Vec<u8>,
    ) -> Result<Self, ShapeRejection> {
        let sample_count = match description.sample_count() {
            Ok(count) => count,
            Err(error) => {
                return Err(ShapeRejection {
                    error: ShapeError::Description(error),
                    samples,
                });
            }
        };
        // `StoredBits::new` accepts only 8, 16 or 32 Bits Allocated, so the
        // divisor is exact and this multiply is the only unchecked step. On
        // wasm32 a count above `usize` is refused here as well as in
        // `sample_count`, because the same overflow is one description
        // refusal either way.
        let expected =
            match sample_count.checked_mul(usize::from(description.bits.bits_allocated() / 8)) {
                Some(bytes) => bytes,
                None => {
                    return Err(ShapeRejection {
                        error: ShapeError::Description(PixelError::LengthOverflow),
                        samples,
                    });
                }
            };
        if samples.len() != expected {
            return Err(ShapeRejection {
                error: ShapeError::Length {
                    expected,
                    actual: samples.len(),
                },
                samples,
            });
        }
        if plane.dimensions() != description.dimensions {
            return Err(ShapeRejection {
                error: ShapeError::PlaneDimensions {
                    expected: description.dimensions,
                    actual: plane.dimensions(),
                },
                samples,
            });
        }
        Ok(Self {
            description,
            plane,
            samples,
        })
    }

    /// The stored pixel description this frame was decoded under.
    pub fn description(&self) -> StoredPixelDescription {
        self.description
    }

    /// The image plane this frame sits on.
    pub fn plane(&self) -> ImagePlane {
        self.plane
    }

    /// The decoded sample buffer.
    pub fn samples(&self) -> &[u8] {
        &self.samples
    }
}

impl Budgeted for DecodedFrame {
    /// The allocated size of the sample buffer.
    fn bytes(&self) -> usize {
        self.samples.len()
    }
}

/// One committed frame, the tier the wasm session caches.
///
/// The session receives stored samples and the extent the commit named, and
/// no `StoredPixelDescription` and no `ImagePlane`. Building a
/// [`DecodedFrame`] would mean fabricating a geometry, so this value carries
/// what the commit itself carried and nothing more. There is no `PartialEq`,
/// because the samples are `Stored` and that type compares by nothing.
///
/// F-247. A committed frame also carries its presentation mask when the
/// session accepted one for it, PS3.3 C.9.2 and C.7.6.11. The mask is part
/// of the cached value: a resident hit restores it with the samples, and
/// [`Budgeted::bytes`] charges it, so the budget sees the mask's own bytes
/// beside the samples it belongs to.
#[derive(Clone, Debug)]
pub struct CommittedFrame<S = Vec<Stored>> {
    columns: u32,
    rows: u32,
    samples: S,
    sample_count: usize,
    /// The mask held by reference count: the one accepted mask the session
    /// and the raster also hold, F-247's review pass 1 ruling. The charge
    /// below is that one holding.
    mask: Option<Rc<PresentationMask>>,
    /// F-300. The frame's own VOI LUT Sequence item, PS3.3 C.11.2, when the
    /// session accepted one for it, held by reference count with the
    /// session. A table belongs to its frame, so a resident show restores
    /// this one and a frame without one draws through its window.
    voi_lut: Option<Rc<LutDescriptor>>,
}

impl<S> CommittedFrame<S> {
    /// The columns the commit named.
    #[must_use]
    pub const fn columns(&self) -> u32 {
        self.columns
    }

    /// The rows the commit named.
    #[must_use]
    pub const fn rows(&self) -> u32 {
        self.rows
    }

    /// Attach or clear the frame's presentation mask, F-247.
    ///
    /// The session calls this on the owned value it removed from the cache,
    /// so the private sample vector is preserved and the entry reinserts
    /// under the same key. The mask's extent is the caller's to validate
    /// against the committed frame before the call. The handle is the one
    /// accepted mask's own, shared by reference with the session and the
    /// raster, F-247's review pass 1 ruling.
    pub fn set_mask(&mut self, mask: Option<Rc<PresentationMask>>) {
        self.mask = mask;
    }

    /// The frame's presentation mask, or `None` when it draws unmasked.
    #[must_use]
    pub fn mask(&self) -> Option<&PresentationMask> {
        self.mask.as_deref()
    }

    /// The frame's mask by its shared handle, the cheap reference-count
    /// bump the session's resident restore takes, F-247.
    #[must_use]
    pub fn mask_shared(&self) -> Option<Rc<PresentationMask>> {
        self.mask.clone()
    }

    /// Attach or clear the frame's own VOI LUT Sequence item, F-300.
    ///
    /// The session calls this on the owned value it removed from the
    /// cache, as [`Self::set_mask`] is called, after it accepted the item
    /// for this frame's identity.
    pub fn set_voi_lut(&mut self, lut: Option<Rc<LutDescriptor>>) {
        self.voi_lut = lut;
    }

    /// The frame's VOI LUT item by its shared handle, or `None` when the
    /// frame draws through its window, F-300.
    #[must_use]
    pub fn voi_lut_shared(&self) -> Option<Rc<LutDescriptor>> {
        self.voi_lut.clone()
    }
}

impl CommittedFrame {
    /// Assemble one committed frame from its extent and its samples.
    ///
    /// The commit carries no mask: one arrives only through
    /// [`Self::set_mask`], after the session validates it.
    pub fn new(columns: u32, rows: u32, samples: Vec<Stored>) -> Self {
        let sample_count = samples.len();
        Self {
            columns,
            rows,
            samples,
            sample_count,
            mask: None,
            voi_lut: None,
        }
    }

    /// The stored samples.
    pub fn samples(&self) -> &[Stored] {
        &self.samples
    }
}

/// One sample's compact word, or `None` when it is not an exact unsigned
/// integer in `0..=65535`.
///
/// The rule is the bit-exact round trip through the `2^23` bias: a value that
/// survives adding and subtracting the bias unchanged has a mantissa that
/// encodes its integer, and negative zero is refused because its bit pattern
/// differs from the positive zero the round trip produces. Every `u16` is
/// admitted, which is why the compact wire form needs no per-sample check on
/// the side that accepts it, F-325.
///
/// This is the one admission rule in the product. [`CommittedFrame::new_compact`]
/// applies it to stored samples, and the decode route applies it to the f32
/// samples it exports, so a frame the decode route sends as u16 words is one
/// `new_compact` would have compacted itself.
#[must_use]
pub fn compact_word(value: f32) -> Option<u16> {
    let bias = 8_388_608.0_f32;
    let bias_bits = bias.to_bits();
    let shifted = value + bias;
    if (shifted - bias).to_bits() != value.to_bits() {
        return None;
    }
    u16::try_from(shifted.to_bits().wrapping_sub(bias_bits)).ok()
}

/// A compact resident sample store for committed frames.
///
/// [`CompactSamples::Full`] holds the original `Vec<Stored>` byte for byte.
/// [`CompactSamples::U16`] holds samples that are all exact unsigned
/// integers in `0..=65535`, decoded back to `Stored(f32::from(v))`.
///
/// Each buffer is held by reference count. [`CommittedFrame::samples_shared`]
/// hands a caller a second handle without copying a sample, and a shown
/// frame's handle owns its samples, so a cache eviction or a replacement
/// under the key cannot invalidate a frame already on screen. A clone of the
/// enum is a reference-count bump, not a sample copy.
#[derive(Clone, Debug)]
pub enum CompactSamples {
    /// The original full-precision samples.
    Full(Rc<Vec<Stored>>),
    /// Exact unsigned integer samples in `0..=65535`.
    U16(Rc<Vec<u16>>),
}

impl CompactSamples {
    /// The sample count.
    #[must_use]
    pub fn len(&self) -> usize {
        match self {
            Self::Full(samples) => samples.len(),
            Self::U16(words) => words.len(),
        }
    }

    /// Whether the store holds no sample.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Restore the samples into `output`, reusing its capacity.
    ///
    /// On a hit with enough capacity this allocates nothing. `f32::from` of
    /// an admitted `u16` is the exact value the cache stored, so the restored
    /// plane and a draw that reads the compact form write the same pixels.
    pub fn restore_into(&self, output: &mut Vec<Stored>) {
        output.clear();
        match self {
            Self::Full(samples) => output.extend_from_slice(samples),
            Self::U16(words) => {
                output.reserve(words.len());
                output.extend(words.iter().map(|&word| Stored(f32::from(word))));
            }
        }
    }
}

impl CommittedFrame<CompactSamples> {
    /// Assemble one committed frame, compacting the samples when every one
    /// is an exact unsigned integer in `0..=65535`.
    ///
    /// The commit carries no mask: one arrives only through
    /// [`Self::set_mask`], after the session validates it.
    pub fn new_compact(columns: u32, rows: u32, samples: Vec<Stored>) -> Self {
        let sample_count = samples.len();
        // One sample's compact word, or `None` when it is not an exact
        // unsigned integer in `0..=65535`, the rule [`compact_word`] states.
        // The compact buffer starts empty and grows only once the first
        // sample passes, so a frame whose first sample falls back, the common
        // signed CT and fractional RGB shapes, allocates no `u16` storage at
        // all. The measured eligible 512 by 512 frame is faster on this lazy
        // push than on a separate eligibility pass or the old reservation
        // before the check.
        let mut compact = Vec::new();
        let mut exact = true;
        for stored in &samples {
            let Some(word) = compact_word(stored.0) else {
                exact = false;
                break;
            };
            compact.push(word);
        }
        let samples = if exact {
            debug_assert_eq!(compact.len(), sample_count);
            CompactSamples::U16(Rc::new(compact))
        } else {
            CompactSamples::Full(Rc::new(samples))
        };
        Self {
            columns,
            rows,
            samples,
            sample_count,
            mask: None,
            voi_lut: None,
        }
    }

    /// Restore the samples into `output`, reusing its capacity.
    ///
    /// On a hit with enough capacity this allocates nothing.
    pub fn restore_into(&self, output: &mut Vec<Stored>) {
        self.samples.restore_into(output);
    }

    /// Assemble one committed frame from its extent and its u16 words.
    ///
    /// The words are already the compact form, and the handle is the
    /// caller's: a session that displays the same frame hands the display
    /// and this entry one `Rc`, so the commit allocates nothing beyond the
    /// words' own buffer and a later eviction or a replacement under the key
    /// cannot change what the session draws. The caller's length rule is the
    /// session's shape check: one or three words per extent pixel, the same
    /// counts `new_compact` admits.
    ///
    /// The commit carries no mask: one arrives only through
    /// [`Self::set_mask`], after the session validates it.
    pub fn new_u16(columns: u32, rows: u32, words: Rc<Vec<u16>>) -> Self {
        let sample_count = words.len();
        Self {
            columns,
            rows,
            samples: CompactSamples::U16(words),
            sample_count,
            mask: None,
            voi_lut: None,
        }
    }

    /// The samples by shared handle, the resident show's zero-copy handle.
    ///
    /// The handle owns its samples, so the caller may keep it across any
    /// later cache call, including an eviction or a replacement under the
    /// frame's key, and still read the frame it was handed. A caller that
    /// keeps it must drop it to let the samples go.
    #[must_use]
    pub fn samples_shared(&self) -> CompactSamples {
        self.samples.clone()
    }
}

impl<S> Budgeted for CommittedFrame<S> {
    /// The decoded sample charge, `size_of::<Stored>()` per sample, plus
    /// the attached mask's own charge, F-247: the bit-plane capacities
    /// `PresentationMask::heap_bytes` counts, plus the mask descriptor's
    /// actual size, the extent and the two display slots the wire carries.
    /// The mask is one holding shared by reference across the session, the
    /// raster and this entry, so the charge is that one holding's own bytes
    /// and never a per-handle copy, F-247's review pass 1 ruling. The
    /// holding is one `Rc` allocation: the pointed-to descriptor plus its
    /// own strong and weak counters, `2 * size_of::<usize>()` beside the
    /// descriptor, review pass 2, N3.
    ///
    /// The shared samples holding's own counters are not charged, so the
    /// charge stays the sample bytes the browser memory bound pins, `16384`
    /// per 64 by 64 frame at `packages/core/browser/stack.mjs:1482` and
    /// `packages/core/browser/stack.mjs:1731`.
    ///
    /// The products saturate at `usize::MAX`, so a sample count no buffer
    /// could hold is a value rather than a panic.
    fn bytes(&self) -> usize {
        let mask = self.mask.as_deref().map_or(0, |mask| {
            mask.heap_bytes() + size_of::<PresentationMask>() + 2 * size_of::<usize>()
        });
        // F-300. The item's input and value tables, one `f32` each per
        // entry, plus the one `Rc` holding, charged as the mask is.
        let voi_lut = self.voi_lut.as_deref().map_or(0, |lut| {
            lut.entry_count()
                .saturating_mul(2 * size_of::<f32>())
                .saturating_add(size_of::<LutDescriptor>() + 2 * size_of::<usize>())
        });
        self.sample_count
            .saturating_mul(core::mem::size_of::<Stored>())
            .saturating_add(mask)
            .saturating_add(voi_lut)
    }
}

/// What a committed lookup presents: the identity of the bytes and the
/// extent the commit named.
///
/// There is no description and no plane here, because a committed frame has
/// neither. The extent is compared exactly, like the decoded tier's metadata.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CommittedSource {
    /// The content id of the committed bytes.
    pub content: ContentId,
    /// The columns the commit named.
    pub columns: u32,
    /// The rows the commit named.
    pub rows: u32,
}

/// One thing an insert or a release did to the decoded tier.
///
/// One per `Admission` field, which is the whole reason deviation D-24
/// exists, and `Released` from `release_series`. Collapsing them throws
/// away what F-031 was built to preserve.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CacheEvent {
    /// A live entry removed to make room for another.
    Evicted {
        /// The frame that left.
        key: FrameKey,
        /// The bytes it was admitted at.
        bytes: usize,
    },
    /// A previous value replaced under the same key.
    Displaced {
        /// The frame whose value was replaced.
        key: FrameKey,
        /// The bytes the previous value was admitted at.
        bytes: usize,
    },
    /// An entry the budget could not hold, never admitted.
    Refused {
        /// The frame that was refused.
        key: FrameKey,
        /// The bytes it would have cost.
        bytes: usize,
    },
    /// Every frame of one series, released by the caller. One event per
    /// series and not one per frame, so a 1,693-frame series cannot fill a
    /// ring drained once per frame. Nothing is emitted when the series held
    /// nothing.
    Released {
        /// The series that was released.
        series: SeriesId,
        /// How many frames left. Saturates at `u32::MAX`.
        frames: u32,
        /// The bytes they were admitted at, summed.
        bytes: usize,
    },
}

/// Event kind for [`CacheEvent::Evicted`]. This crate's kinds are 1 to 5 and
/// 7, with the viewport's presented kind 6 between. No registry this sprint,
/// which the S12 design round decided for F-032 and F-034 together.
pub const KIND_EVICTED: u32 = 1;
/// Event kind for [`CacheEvent::Displaced`].
pub const KIND_DISPLACED: u32 = 2;
/// Event kind for [`CacheEvent::Refused`].
pub const KIND_REFUSED: u32 = 3;
/// Event kind for a pressure-band crossing or a requested pressure reading.
///
/// F-034. The number sits in the same range as the three cache kinds. There
/// is no event-kind registry this sprint, so a test pins it.
pub const KIND_PRESSURE: u32 = 4;
/// Event kind for a budget change. F-034, pinned the same way.
pub const KIND_BUDGET_CHANGED: u32 = 5;
/// Event kind for [`CacheEvent::Released`]. F-226. One series release, not
/// one per frame, pinned the same way as the five above it.
pub const KIND_RELEASED: u32 = 7;

/// Section 17.3's `Event`, field for field. 48 bytes.
///
/// `viewport` is `u32::MAX` for a cache event, because an eviction belongs to
/// no viewport and zero is a valid viewport id.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Pod, Zeroable)]
pub struct RingEvent {
    /// Which event this is. A cache event carries one of this crate's
    /// `KIND_` constants. Kind 6, a presented frame, is
    /// `ocelli_viewport::boundary::KIND_PRESENTED`.
    pub kind: u32,
    /// The viewport the event belongs to, or `u32::MAX` for a cache event.
    pub viewport: u32,
    /// The ring-wide sequence number the caller assigned.
    pub seq: u64,
    /// The event payload. For a keyed cache event, the key and byte count,
    /// and for `Released`, the series, frames and bytes.
    pub payload: [u8; 32],
}

impl CacheEvent {
    /// Encode into section 17.3's envelope with the caller's sequence number.
    ///
    /// The keyed events carry `series` as `u64`, `instance` and `frame` as
    /// `u32`, and `bytes` as `u64`, little-endian, in that order, with the
    /// last eight bytes reserved and zeroed. `Released` carries `series` as
    /// `u64`, `frames` as `u32`, a zero `u32` where `frame` sits, and
    /// `bytes` as `u64`, so every kind `encode` writes keeps `bytes` at
    /// offset 16.
    /// Little-endian is not a choice: wasm32 is little-endian and section
    /// 17.1 says the wire format is.
    pub fn encode(&self, seq: u64) -> RingEvent {
        let mut payload = [0_u8; 32];
        let (kind, key, bytes) = match *self {
            Self::Released {
                series,
                frames,
                bytes,
            } => {
                payload[0..8].copy_from_slice(&series.0.to_le_bytes());
                payload[8..12].copy_from_slice(&frames.to_le_bytes());
                // The zero u32 at 12 is what keeps `bytes` at 16 for every
                // kind. The last eight bytes stay reserved zeros.
                payload[16..24]
                    .copy_from_slice(&u64::try_from(bytes).unwrap_or(u64::MAX).to_le_bytes());
                return RingEvent {
                    kind: KIND_RELEASED,
                    viewport: u32::MAX,
                    seq,
                    payload,
                };
            }
            Self::Evicted { key, bytes } => (KIND_EVICTED, key, bytes),
            Self::Displaced { key, bytes } => (KIND_DISPLACED, key, bytes),
            Self::Refused { key, bytes } => (KIND_REFUSED, key, bytes),
        };
        payload[0..8].copy_from_slice(&key.series.0.to_le_bytes());
        payload[8..12].copy_from_slice(&key.instance.to_le_bytes());
        payload[12..16].copy_from_slice(&key.frame.to_le_bytes());
        payload[16..24].copy_from_slice(&u64::try_from(bytes).unwrap_or(u64::MAX).to_le_bytes());
        RingEvent {
            kind,
            viewport: u32::MAX,
            seq,
            payload,
        }
    }
}

/// The events one `ImageCache::insert` or `ImageCache::release_series`
/// produced, in the order they happened.
///
/// Built on the insert and release paths, which are not render-loop calls, so
/// building this value allocates as `Lru::insert` already does.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CacheEvents {
    events: Vec<CacheEvent>,
}

impl CacheEvents {
    /// The events in order. A displaced value comes before any eviction,
    /// because `Lru::insert` releases it before eviction begins.
    pub fn events(&self) -> &[CacheEvent] {
        &self.events
    }

    /// Whether nothing was displaced, evicted, refused or released.
    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }

    /// How many events the insert or release produced.
    pub fn len(&self) -> usize {
        self.events.len()
    }
}

/// What a lookup presents: the identity of the bytes, the description and
/// the plane the caller now holds.
///
/// The description and the plane are compared exactly, not hashed, because a
/// re-process can correct Pixel Spacing or Image Position and keep both the
/// UID and the pixel bytes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameSource {
    /// The content id of the encoded bytes.
    pub content: ContentId,
    /// The stored pixel description the caller holds.
    pub description: StoredPixelDescription,
    /// The image plane the caller holds.
    pub plane: ImagePlane,
}

/// The three answers a lookup can give.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FrameLookup<'a, V = DecodedFrame> {
    /// The frame under the key answers for the presented source.
    Hit(&'a V),
    /// No frame is held under the key.
    Miss,
    /// A frame from other bytes or metadata was held and has been removed.
    /// `bytes` is the sample length it was admitted at, so a caller can
    /// count what left. A second identical stale lookup is a miss.
    Stale { bytes: usize },
}

/// One held value and the identity of the bytes it came from.
///
/// This is the `Lru`'s value type, so [`Budgeted::bytes`] is the value's own
/// byte count and every admitted size and event payload is what it was
/// before the identity moved into the lookup.
struct HeldValue<V> {
    content: ContentId,
    value: V,
}

impl<V: Budgeted> Budgeted for HeldValue<V> {
    /// The allocated size of the held value.
    fn bytes(&self) -> usize {
        self.value.bytes()
    }
}

/// The decoded and committed tiers: frames in an `Lru` sized by the caller.
///
/// Each held value carries the [`ContentId`] of the bytes it came from, and
/// a lookup answers only when that identity and the value's own metadata
/// match what the caller presents. The decoded tier's metadata is the
/// description and the plane. The committed tier's is the extent.
pub struct ImageCache<V: Budgeted = DecodedFrame> {
    decoded: Lru<FrameKey, HeldValue<V>>,
}

impl<V: Budgeted> ImageCache<V> {
    /// An empty tier holding at most `budget` bytes.
    pub fn new(budget: usize) -> Self {
        Self {
            decoded: Lru::new(CacheTier::Decoded, budget),
        }
    }

    /// Insert a value from bytes whose identity is `content`, and return the
    /// events the caller must emit.
    ///
    /// The evicted entries are converted in the order `Admission` returned
    /// them, least recently used first.
    pub fn insert(&mut self, key: FrameKey, content: ContentId, value: V) -> CacheEvents {
        let admission = self.decoded.insert(key, HeldValue { content, value });
        let mut events = CacheEvents::default();
        if let Some(displaced) = admission.displaced {
            events.events.push(CacheEvent::Displaced {
                key,
                bytes: displaced.bytes(),
            });
        }
        for (evicted_key, evicted) in admission.evicted {
            events.events.push(CacheEvent::Evicted {
                key: evicted_key,
                bytes: evicted.bytes(),
            });
        }
        if let Some((refused_key, refused)) = admission.refused {
            events.events.push(CacheEvent::Refused {
                key: refused_key,
                bytes: refused.bytes(),
            });
        }
        events
    }

    /// Move the budget and return the evictions only, in F-034's order: the
    /// caller emits these first and a budget-changed event after them.
    ///
    /// A control does not displace and nothing is refused by a shrink, so
    /// the `Admission` carries evictions and nothing else.
    pub fn set_budget(&mut self, budget: usize) -> CacheEvents {
        let admission = self.decoded.set_budget(budget);
        let mut events = CacheEvents::default();
        for (evicted_key, evicted) in admission.evicted {
            events.events.push(CacheEvent::Evicted {
                key: evicted_key,
                bytes: evicted.bytes(),
            });
        }
        events
    }

    /// Release every frame of `series`. One `Released` event, or none when
    /// nothing was held.
    ///
    /// The range ends at the series' own last key and not at the next
    /// series' first, so nothing of a neighbour series leaves. A repeat
    /// call finds nothing held and emits nothing.
    pub fn release_series(&mut self, series: SeriesId) -> CacheEvents {
        let released = self
            .decoded
            .remove_range(FrameKey::new(series, 0, 0)..=FrameKey::new(series, u32::MAX, u32::MAX));
        let mut events = CacheEvents::default();
        if !released.is_empty() {
            let frames = u32::try_from(released.len()).unwrap_or(u32::MAX);
            let bytes = released.iter().map(|(_, frame)| frame.bytes()).sum();
            events.events.push(CacheEvent::Released {
                series,
                frames,
                bytes,
            });
        }
        events
    }

    /// Whether the key is live. This is not a use, so it does not change
    /// which frame leaves next.
    #[must_use]
    pub fn contains(&self, key: &FrameKey) -> bool {
        self.decoded.contains_key(key)
    }

    /// Explicitly release a frame. Not an eviction, and emits no event.
    pub fn remove(&mut self, key: &FrameKey) -> Option<V> {
        self.decoded.remove(key).map(|held| held.value)
    }

    /// The tier's pressure signal. Telemetry, not a use.
    pub fn pressure(&self) -> Pressure {
        self.decoded.pressure()
    }

    /// The number of live entries.
    #[must_use]
    pub fn len(&self) -> usize {
        self.decoded.len()
    }

    /// Whether the tier holds nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.decoded.is_empty()
    }

    /// The lookup under `key` for a `matches` predicate, shared by the two
    /// tiers.
    ///
    /// Reading is a use, so a hit becomes the most recently used. A value
    /// held under the key that does not match is removed and reported as
    /// [`FrameLookup::Stale`] with the byte count it was admitted at. The
    /// removal is explicit and emits no event. Validation precedes the
    /// return, so a lookup never serves a value that does not answer for
    /// the source it was given.
    fn lookup(
        &mut self,
        key: &FrameKey,
        matches: impl FnOnce(&HeldValue<V>) -> bool,
    ) -> FrameLookup<'_, V> {
        let entry = self.decoded.get(key);
        let Some(held) = entry else {
            return FrameLookup::Miss;
        };
        let stale = !matches(held);
        // The reference is not used past this line, so on the stale path the
        // map is free to take back. The bytes reported are those of the
        // entry the removal actually returned. The reference that escapes on
        // the hit path is taken by a second read, because a loan that may
        // escape into the return cannot be the one the removal ended.
        if stale {
            let bytes = self.decoded.remove(key).map_or(0, |h| h.bytes());
            return FrameLookup::Stale { bytes };
        }
        match self.decoded.get(key) {
            Some(held) => FrameLookup::Hit(&held.value),
            None => FrameLookup::Miss,
        }
    }
}

impl ImageCache<DecodedFrame> {
    /// Read the frame under `key` that answers for `source`.
    pub fn get(&mut self, key: &FrameKey, source: &FrameSource) -> FrameLookup<'_, DecodedFrame> {
        self.lookup(key, |held| {
            held.content == source.content
                && held.value.description() == source.description
                && held.value.plane() == source.plane
        })
    }
}

/// Whether a held committed frame answers for `source`: the content id and
/// both extents match exactly. `get` and `peek` share this predicate so the
/// two reads cannot diverge, F-324.
fn committed_answers<S>(held: &HeldValue<CommittedFrame<S>>, source: &CommittedSource) -> bool {
    held.content == source.content
        && held.value.columns() == source.columns
        && held.value.rows() == source.rows
}

impl<S> ImageCache<CommittedFrame<S>> {
    /// Read the committed frame under `key` that answers for `source`.
    pub fn get(
        &mut self,
        key: &FrameKey,
        source: &CommittedSource,
    ) -> FrameLookup<'_, CommittedFrame<S>> {
        self.lookup(key, |held| committed_answers(held, source))
    }

    /// The committed frame under `key` that answers for `source`, or `None`.
    ///
    /// A query is not a use, F-324: it reads through [`Lru::peek`], so it
    /// moves no recency and removes no mismatch. A caller that wants to keep
    /// a resident entry's presentation state across a re-cache asks here and
    /// not through [`Self::get`], whose tick would reorder eviction and whose
    /// stale rule would silently drop the entry.
    ///
    /// The answer is exact in all three fields, so a frame from other bytes
    /// or another extent is not returned even though its key is held.
    #[must_use]
    pub fn peek(&self, key: &FrameKey, source: &CommittedSource) -> Option<&CommittedFrame<S>> {
        self.decoded
            .peek(key)
            .and_then(|held| committed_answers(held, source).then_some(&held.value))
    }

    /// Whether the key holds a frame that answers for `source`.
    ///
    /// A query is not a use: it moves no recency and removes no mismatch,
    /// because a query is telemetry. The answer is exact in all three
    /// fields, so a frame from other bytes or another extent is not
    /// resident even though its key is held.
    #[must_use]
    pub fn is_resident(&self, key: &FrameKey, source: &CommittedSource) -> bool {
        self.peek(key, source).is_some()
    }
}

impl<V: Budgeted> core::fmt::Debug for ImageCache<V> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        // Written out because the `Lru` this wraps has no `Debug`, and a
        // derived one would demand one of the value too.
        let pressure = self.pressure();
        f.debug_struct("ImageCache")
            .field("tier", &pressure.tier)
            .field("used", &pressure.used)
            .field("budget", &pressure.budget)
            .field("entries", &self.len())
            .finish()
    }
}

#[cfg(test)]
mod handoff_tests {
    use super::{FrameKey, HandoffError, HandoffMeta, SeriesId};

    /// `0x0102_0304_0506_0708` little-endian is `08 07 06 05 04 03 02 01`.
    /// `0xA0B0_C0D0` little-endian is `D0 C0 B0 A0`.
    /// `0x1122_3344` little-endian is `44 33 22 11`.
    /// `524_288 = 0x0008_0000`, eight bytes little-endian, is
    /// `00 00 08 00 00 00 00 00`.
    const WIRE: [u8; 24] = [
        0x08, 0x07, 0x06, 0x05, 0x04, 0x03, 0x02, 0x01, 0xD0, 0xC0, 0xB0, 0xA0, 0x44, 0x33, 0x22,
        0x11, 0x00, 0x00, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00,
    ];

    fn sample() -> HandoffMeta {
        HandoffMeta::new(
            SeriesId(0x0102_0304_0506_0708),
            0xA0B0_C0D0,
            0x1122_3344,
            524_288,
        )
    }

    #[test]
    fn fields_round_trip_little_endian() {
        let meta = sample();
        assert_eq!(core::mem::size_of::<HandoffMeta>(), HandoffMeta::BYTES);
        assert_eq!(HandoffMeta::BYTES, 24);
        assert_eq!(core::mem::align_of::<HandoffMeta>(), 8);
        assert_eq!(core::mem::offset_of!(HandoffMeta, series), 0);
        assert_eq!(core::mem::offset_of!(HandoffMeta, instance), 8);
        assert_eq!(core::mem::offset_of!(HandoffMeta, frame), 12);
        assert_eq!(core::mem::offset_of!(HandoffMeta, bytes), 16);
        assert_eq!(meta.to_le_bytes(), WIRE);
        assert_eq!(HandoffMeta::from_le_bytes(WIRE), meta);
        assert_eq!(
            meta.key(),
            FrameKey::new(SeriesId(0x0102_0304_0506_0708), 0xA0B0_C0D0, 0x1122_3344,)
        );
    }

    #[test]
    fn refuses_a_length_that_disagrees_with_the_buffer() {
        // `instance` is 2 and `frame` is 3. Only `bytes` is the length.
        let meta = HandoffMeta::new(SeriesId(9), 2, 3, 4);
        assert_eq!(meta.check_buffer(&[0, 0, 0, 0]), Ok(()));
        assert_eq!(
            meta.check_buffer(&[0, 0]),
            Err(HandoffError::Length {
                expected: 4,
                actual: 2,
            })
        );
        assert_eq!(
            meta.check_buffer(&[0, 0, 0]),
            Err(HandoffError::Length {
                expected: 4,
                actual: 3,
            })
        );
        assert_eq!(
            meta.check_buffer(&[0, 0, 0, 0, 0]),
            Err(HandoffError::Length {
                expected: 4,
                actual: 5,
            })
        );
        let empty = HandoffMeta::new(SeriesId(9), 2, 3, 0);
        assert_eq!(empty.check_buffer(&[]), Ok(()));
        assert_eq!(
            empty.check_buffer(&[0]),
            Err(HandoffError::Length {
                expected: 0,
                actual: 1,
            })
        );
    }
}

#[cfg(test)]
mod content_id_tests {
    use super::{ContentId, fold};

    #[test]
    fn fixture_fnv1a_reference_vectors() {
        // The IETF FNV draft's test vectors for the 64-bit FNV-1a variant,
        // over the private fold because `ContentId::of` always adds the
        // length prefixes. Each expected value is from the draft and not
        // from this implementation.
        assert_eq!(
            fold(ContentId::FNV_OFFSET_BASIS, b""),
            0xcbf2_9ce4_8422_2325
        );
        assert_eq!(
            fold(ContentId::FNV_OFFSET_BASIS, b"a"),
            0xaf63_dc4c_8601_ec8c
        );
        assert_eq!(
            fold(ContentId::FNV_OFFSET_BASIS, b"foobar"),
            0x8594_4171_f739_67e8
        );
        assert_eq!(
            fold(ContentId::FNV_OFFSET_BASIS, b"abc"),
            0xe71f_a219_0541_574b
        );
    }
}

#[cfg(test)]
mod released_tests {
    use super::{CacheEvent, KIND_RELEASED, SeriesId};

    /// The same hand-written byte style as `handoff_tests`' `WIRE`. series
    /// `0x0102_0304_0506_0708` little-endian is `08 07 06 05 04 03 02 01`.
    /// `frames` `0xA0B0_C0D0` little-endian is `D0 C0 B0 A0`. A zero `u32`
    /// sits at 12. `524_288 = 0x0008_0000`, eight bytes little-endian, is
    /// `00 00 08 00 00 00 00 00`. The last eight bytes are reserved zeros.
    #[test]
    fn a_released_event_encodes_the_series_release_payload() {
        let event = CacheEvent::Released {
            series: SeriesId(0x0102_0304_0506_0708),
            frames: 0xA0B0_C0D0,
            bytes: 524_288,
        }
        .encode(9);
        assert_eq!(event.kind, KIND_RELEASED);
        assert_eq!(KIND_RELEASED, 7);
        assert_eq!(event.viewport, u32::MAX);
        assert_eq!(event.seq, 9);
        assert_eq!(
            event.payload[0..8],
            [0x08, 0x07, 0x06, 0x05, 0x04, 0x03, 0x02, 0x01]
        );
        assert_eq!(event.payload[8..12], [0xD0, 0xC0, 0xB0, 0xA0]);
        assert_eq!(event.payload[12..16], [0x00, 0x00, 0x00, 0x00]);
        assert_eq!(
            event.payload[16..24],
            [0x00, 0x00, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00]
        );
        assert!(event.payload[24..].iter().all(|byte| *byte == 0));
    }
}

#[cfg(test)]
mod committed_peek_tests {
    use super::{
        CacheEvent, CommittedFrame, CommittedSource, ContentId, FrameKey, ImageCache, SeriesId,
    };
    use ocelli_core::Stored;

    fn key(instance: u32) -> FrameKey {
        FrameKey::new(SeriesId(5), instance, 0)
    }

    /// One 1 by 1 committed frame holding `value`, four bytes.
    fn frame(value: f32) -> CommittedFrame {
        CommittedFrame::new(1, 1, vec![Stored(value)])
    }

    fn source(content: u64) -> CommittedSource {
        CommittedSource {
            content: ContentId(content),
            columns: 1,
            rows: 1,
        }
    }

    /// F-324 AC7. `peek` answers for the matching frame and is not a use: it
    /// moves no recency, so the entry it read stays the least recently used
    /// and is the one a third insert evicts. A `get`-based preserve would tick
    /// the entry and evict the neighbour instead.
    #[test]
    fn peek_returns_the_matching_frame_without_moving_recency() {
        let mut cache = ImageCache::<CommittedFrame>::new(8);
        let (a, b, c) = (key(0), key(1), key(2));
        assert!(cache.insert(a, ContentId(1), frame(10.0)).is_empty());
        assert!(cache.insert(b, ContentId(2), frame(20.0)).is_empty());
        assert_eq!(
            cache
                .peek(&a, &source(1))
                .and_then(|held| held.samples().first().map(|stored| stored.0)),
            Some(10.0)
        );
        assert!(cache.is_resident(&a, &source(1)), "is_resident agrees");

        let events = cache.insert(c, ContentId(3), frame(30.0));
        assert_eq!(
            events.events(),
            &[CacheEvent::Evicted { key: a, bytes: 4 }],
            "the peeked entry is still the least recently used"
        );
        assert!(!cache.contains(&a));
        assert!(cache.is_resident(&b, &source(2)));
        assert!(cache.is_resident(&c, &source(3)));
    }

    /// F-324 AC7. A mismatched `peek` removes nothing and charges nothing: it
    /// is the query `is_resident` already promised. A `get`-based preserve
    /// would drop the stale entry.
    #[test]
    fn peek_does_not_remove_a_mismatched_entry() {
        let mut cache = ImageCache::<CommittedFrame>::new(8);
        let a = key(0);
        assert!(cache.insert(a, ContentId(1), frame(10.0)).is_empty());
        let used = cache.pressure().used;

        assert!(cache.peek(&a, &source(2)).is_none());
        assert!(!cache.is_resident(&a, &source(2)));
        assert!(cache.contains(&a), "a query removes nothing");
        assert_eq!(cache.len(), 1);
        assert_eq!(cache.pressure().used, used);

        assert!(cache.is_resident(&a, &source(1)));
        assert_eq!(
            cache
                .peek(&a, &source(1))
                .and_then(|held| held.samples().first().map(|stored| stored.0)),
            Some(10.0)
        );
    }
}

#[cfg(test)]
mod compact_tests {
    use super::{Budgeted, CommittedFrame, CompactSamples, Stored};
    use alloc::rc::Rc;
    use alloc::vec::Vec;

    #[test]
    fn u16_roundtrip_all_values() {
        let mut samples: Vec<Stored> = Vec::new();
        for v in 0_u16..=u16::MAX {
            samples.push(Stored(f32::from(v)));
        }
        let frame = CommittedFrame::new_compact(256, 256, samples.clone());
        assert!(matches!(&frame.samples, CompactSamples::U16(_)));
        let mut out: Vec<Stored> = Vec::new();
        frame.restore_into(&mut out);
        assert_eq!(out.len(), samples.len());
        for (a, b) in out.iter().zip(samples.iter()) {
            assert_eq!(a.0.to_bits(), b.0.to_bits());
        }
        assert_eq!(
            frame.bytes(),
            samples.len() * core::mem::size_of::<Stored>()
        );
    }

    #[test]
    fn fallback_preserves_bits_and_order() {
        let bad = f32::from_bits(0x7f80_0001);
        let inputs = [Stored(1.0), Stored(bad), Stored(2.0)];
        let frame = CommittedFrame::new_compact(1, 3, inputs.to_vec());
        assert!(matches!(&frame.samples, CompactSamples::Full(_)));
        let mut out: Vec<Stored> = Vec::new();
        frame.restore_into(&mut out);
        assert_eq!(out.len(), inputs.len());
        for (a, b) in out.iter().zip(inputs.iter()) {
            assert_eq!(a.0.to_bits(), b.0.to_bits());
        }
        let probes = [
            -0.0_f32,
            -1.0_f32,
            1.5_f32,
            f32::NAN,
            f32::INFINITY,
            65_536.0_f32,
            f32::from_bits(1),
            f32::from_bits(0x7f80_0001),
        ];
        for p in probes {
            let single = [Stored(1.0), Stored(p), Stored(2.0)];
            let f = CommittedFrame::new_compact(1, 3, single.to_vec());
            assert!(matches!(&f.samples, CompactSamples::Full(_)));
            let mut o: Vec<Stored> = Vec::new();
            f.restore_into(&mut o);
            assert_eq!(o.len(), single.len());
            for (a, b) in o.iter().zip(single.iter()) {
                assert_eq!(a.0.to_bits(), b.0.to_bits());
            }
        }
    }

    /// The admission rule on its own, so a mutation in it is red here before
    /// any route test can hide behind a length check.
    #[test]
    fn compact_word_admits_exactly_the_u16_range() {
        use super::compact_word;

        // Every word in the range is admitted and is its own value.
        for value in 0_u16..=u16::MAX {
            assert_eq!(compact_word(f32::from(value)), Some(value), "{value}");
        }
        // The refusals: above the range, negative, negative zero, and a
        // fraction. The positive zero beside the negative one is the pair the
        // negative zero's refusal is about.
        assert_eq!(compact_word(0.0), Some(0));
        for refused in [-0.0_f32, -1.0_f32, 1.5_f32, 65_535.5_f32, 65_536.0_f32] {
            assert_eq!(compact_word(refused), None, "{refused}");
        }
    }

    /// The non-finite and signed shapes beside the range: a NaN, either
    /// infinity, a subnormal and every signed CT value in `-1024..=-1` are
    /// refused, so the compact wire never carries a wrapped word.
    #[test]
    fn compact_word_refuses_non_finite_and_signed_values() {
        use super::compact_word;

        for refused in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert_eq!(compact_word(refused), None, "{refused}");
        }
        // The smallest positive subnormal and its negative.
        let subnormal = f32::MIN_POSITIVE / 2.0;
        assert!(subnormal > 0.0 && subnormal < f32::MIN_POSITIVE);
        assert_eq!(compact_word(subnormal), None);
        assert_eq!(compact_word(-subnormal), None);
        // Signed CT's own stored range: the values below the u16 floor.
        for value in -1024_i32..=-1 {
            let stored = f32::from(i16::try_from(value).unwrap_or(0));
            assert_eq!(compact_word(stored), None, "{value}");
        }
    }

    /// A cache entry built from the u16 wire is the entry `new_compact`
    /// builds from the same samples, word for word, with the same charge.
    #[test]
    fn u16_wire_entry_equals_new_compact() {
        use super::compact_word;

        const SIDE: usize = 512;
        let samples: Vec<Stored> = (0..SIDE * SIDE)
            .map(|index| Stored(f32::from(u16::try_from(index % 65_536).unwrap_or(0))))
            .collect();
        let words: Vec<u16> = samples
            .iter()
            .map(|stored| match compact_word(stored.0) {
                Some(word) => word,
                None => unreachable!("every sample is in the u16 range"),
            })
            .collect();
        let from_f32 = CommittedFrame::new_compact(
            u32::try_from(SIDE).unwrap_or(0),
            u32::try_from(SIDE).unwrap_or(0),
            samples.clone(),
        );
        let from_u16 = CommittedFrame::new_u16(
            u32::try_from(SIDE).unwrap_or(0),
            u32::try_from(SIDE).unwrap_or(0),
            Rc::new(words),
        );
        match (&from_f32.samples, &from_u16.samples) {
            (CompactSamples::U16(a), CompactSamples::U16(b)) => {
                assert_eq!(a.as_slice(), b.as_slice())
            }
            _ => unreachable!("both forms are the compact one"),
        }
        assert_eq!(from_f32.bytes(), from_u16.bytes());
        let mut a: Vec<Stored> = Vec::new();
        let mut b: Vec<Stored> = Vec::new();
        from_f32.restore_into(&mut a);
        from_u16.restore_into(&mut b);
        assert_eq!(a.len(), b.len());
        for (left, right) in a.iter().zip(b.iter()) {
            assert_eq!(left.0.to_bits(), right.0.to_bits());
        }
    }

    /// Timing measurement for the compact path, ignored by default.
    ///
    /// Run in release with `cargo test --release -p ocelli-cache --lib --
    /// --ignored --nocapture compact_allocation_timing`. The old strategy
    /// reserves `Vec::with_capacity` before the eligibility check, the lazy
    /// strategy starts empty and grows on the first eligible sample, and the
    /// two-pass strategy checks eligibility in a pass that allocates nothing
    /// and reserves once. All three run on the same eligible 512 by 512
    /// frame. The lazy strategy is the shipped one because it measured
    /// fastest on the eligible case.
    #[test]
    #[ignore = "timing measurement, run explicitly in release"]
    fn compact_allocation_timing() {
        use std::hint::black_box;
        use std::time::Instant;

        const SIDE: usize = 512;
        const ROUNDS: usize = 1000;
        let samples: Vec<Stored> = (0..SIDE * SIDE)
            .map(|index| Stored(f32::from(u16::try_from(index % 65_536).unwrap_or(0))))
            .collect();
        let bias = 8_388_608.0_f32;
        let bias_bits = bias.to_bits();
        let old_prealloc = |input: &[Stored]| -> usize {
            let mut compact = Vec::with_capacity(input.len());
            let mut exact = true;
            for stored in input {
                let v = stored.0;
                let shifted = v + bias;
                if (shifted - bias).to_bits() != v.to_bits() {
                    exact = false;
                    break;
                }
                match u16::try_from(shifted.to_bits().wrapping_sub(bias_bits)) {
                    Ok(word) => compact.push(word),
                    Err(_) => {
                        exact = false;
                        break;
                    }
                }
            }
            if exact { black_box(compact.len()) } else { 0 }
        };
        let lazy_push = |input: &[Stored]| -> usize {
            let mut compact = Vec::new();
            let mut exact = true;
            for stored in input {
                let v = stored.0;
                let shifted = v + bias;
                if (shifted - bias).to_bits() != v.to_bits() {
                    exact = false;
                    break;
                }
                match u16::try_from(shifted.to_bits().wrapping_sub(bias_bits)) {
                    Ok(word) => compact.push(word),
                    Err(_) => {
                        exact = false;
                        break;
                    }
                }
            }
            if exact { black_box(compact.len()) } else { 0 }
        };
        let two_pass = |input: &[Stored]| -> usize {
            let word = |value: f32| -> Option<u16> {
                let shifted = value + bias;
                if (shifted - bias).to_bits() != value.to_bits() {
                    return None;
                }
                u16::try_from(shifted.to_bits().wrapping_sub(bias_bits)).ok()
            };
            if input.iter().all(|stored| word(stored.0).is_some()) {
                let mut compact = Vec::with_capacity(input.len());
                for stored in input {
                    if let Some(word) = word(stored.0) {
                        compact.push(word);
                    }
                }
                black_box(compact.len())
            } else {
                0
            }
        };

        let mut old = Vec::with_capacity(ROUNDS);
        let mut lazy = Vec::with_capacity(ROUNDS);
        let mut new = Vec::with_capacity(ROUNDS);
        for _ in 0..ROUNDS {
            let start = Instant::now();
            black_box(old_prealloc(&samples));
            old.push(start.elapsed().as_nanos());
            let start = Instant::now();
            black_box(lazy_push(&samples));
            lazy.push(start.elapsed().as_nanos());
            let start = Instant::now();
            black_box(two_pass(&samples));
            new.push(start.elapsed().as_nanos());
        }
        old.sort_unstable();
        lazy.sort_unstable();
        new.sort_unstable();
        let median = |ns: &[u128]| ns.get(ROUNDS / 2).copied().unwrap_or(0);
        println!(
            "512x512 eligible: old prealloc {} ns, lazy push {} ns, two-pass {} ns",
            median(&old),
            median(&lazy),
            median(&new)
        );
        // The shipped function takes the compact path on this frame.
        let frame = CommittedFrame::new_compact(512, 512, samples);
        assert!(matches!(&frame.samples, CompactSamples::U16(_)));
    }

    #[test]
    fn capacity_reuse() {
        let mut samples: Vec<Stored> = Vec::new();
        for v in 0_u16..=u16::MAX {
            samples.push(Stored(f32::from(v)));
        }
        let frame = CommittedFrame::new_compact(256, 256, samples);
        let mut out: Vec<Stored> = Vec::with_capacity(65_536);
        let ptr = out.as_ptr();
        frame.restore_into(&mut out);
        assert_eq!(out.as_ptr(), ptr);
        assert_eq!(out.len(), 65_536);
        let bad = f32::from_bits(0x7f80_0001);
        let small = [Stored(1.0), Stored(bad), Stored(2.0)];
        let f2 = CommittedFrame::new_compact(1, 3, small.to_vec());
        assert!(matches!(&f2.samples, CompactSamples::Full(_)));
        let ptr2 = out.as_ptr();
        f2.restore_into(&mut out);
        assert_eq!(out.as_ptr(), ptr2);
        assert_eq!(out.len(), small.len());
        for (a, b) in out.iter().zip(small.iter()) {
            assert_eq!(a.0.to_bits(), b.0.to_bits());
        }
    }
}
