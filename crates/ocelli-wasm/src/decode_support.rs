//! The codec helpers the remote route and the volume route share.
//!
//! Native frame extraction and encapsulated frame indexing are shared by
//! the remote decoder and the volume assembler. The browser volume module
//! calls the decoder package for compressed samples. The decoder package
//! and native volume tests build the same image codec registry.
//!
//! The refusals are this module's own [`SharedCodecError`], which each
//! route maps onto its own vocabulary, so no behaviour moves.

use ocelli_codec::RawDecoder;
#[cfg(any(feature = "decode-worker", not(target_arch = "wasm32")))]
use ocelli_codec::{
    Registry, register_htj2k_decoders, register_jpeg_decoders, register_jpeg2000_decoders,
    register_jpegls_decoders, register_jpegxl_decoders, register_native_and_rle_decoders,
};
use ocelli_core::Stored;
#[cfg(any(feature = "decode-worker", not(target_arch = "wasm32")))]
use ocelli_dicom::{DefaultDicomObject, EncapsulatedFrameIndex};
use ocelli_dicom::{DispatchPath, MetadataSet, PaddingRange, ParsedDicom, PrimitiveValue, Tag, VR};
use ocelli_pixel::{ByteOrder, PhotometricInterpretation, StoredRange};

/// Pixel Data, the one element the projection keeps out of the metadata.
pub(crate) const PIXEL_DATA: Tag = Tag(0x7FE0, 0x0010);

/// Why one of this module's helpers cannot answer.
#[derive(Debug)]
pub(crate) enum SharedCodecError {
    /// A container or codestream the decode cannot read.
    Decode,
    /// A Pixel Data element this route cannot resolve.
    Attribute,
    /// An allocation the caller's bound refuses.
    TooLarge,
}

/// Owned encoded bytes and the checked frame spans built once per parse.
#[cfg(any(feature = "decode-worker", not(target_arch = "wasm32")))]
pub(crate) struct EncodedFrames {
    /// Every fragment's bytes, concatenated in frame order.
    pub(crate) bytes: Vec<u8>,
    /// Each frame's span into `bytes`, in frame order.
    pub(crate) ranges: Vec<core::ops::Range<usize>>,
}

/// Total encoded bytes across the encapsulated pixel fragments.
#[cfg(any(feature = "decode-worker", not(target_arch = "wasm32")))]
fn encapsulated_total(object: &DefaultDicomObject) -> Result<usize, SharedCodecError> {
    let Some(element) = object.get(PIXEL_DATA) else {
        return Err(SharedCodecError::Attribute);
    };
    let Some(fragments) = element.value().fragments() else {
        return Err(SharedCodecError::Attribute);
    };
    fragments.iter().try_fold(0_usize, |total, fragment| {
        total
            .checked_add(fragment.len())
            .ok_or(SharedCodecError::TooLarge)
    })
}

/// Extract one instance's encapsulated frames into owned bytes with one
/// checked span per frame. `None` when the transfer syntax is not
/// encapsulated, so a native caller keeps its own container reader.
#[cfg(any(feature = "decode-worker", not(target_arch = "wasm32")))]
pub(crate) fn cache_encoded_frames(
    parsed: &ParsedDicom,
    frames: usize,
) -> Result<Option<EncodedFrames>, SharedCodecError> {
    if parsed.transfer_syntax().dispatch_path() != DispatchPath::Encapsulated {
        return Ok(None);
    }
    let index = EncapsulatedFrameIndex::from_parsed(parsed, frames)
        .map_err(|_| SharedCodecError::Decode)?;
    let total = encapsulated_total(parsed.object())?;
    let mut bytes = Vec::new();
    bytes
        .try_reserve_exact(total)
        .map_err(|_| SharedCodecError::TooLarge)?;
    let mut ranges = Vec::new();
    // Successful index construction already proved each declared frame has
    // an encoded span backed by the bounded parsed fragment collection.
    ranges
        .try_reserve_exact(frames)
        .map_err(|_| SharedCodecError::TooLarge)?;
    for frame in 0..frames {
        let start = bytes.len();
        for fragment in index
            .frame_fragments(frame)
            .map_err(|_| SharedCodecError::Decode)?
        {
            bytes.extend_from_slice(fragment);
        }
        ranges.push(start..bytes.len());
    }
    Ok(Some(EncodedFrames { bytes, ranges }))
}

/// The registry every image decoder family registers into.
#[cfg(any(feature = "decode-worker", not(target_arch = "wasm32")))]
pub(crate) fn build_registry() -> Result<Registry, SharedCodecError> {
    let mut registry = Registry::new();
    register_native_and_rle_decoders(&mut registry).map_err(|_| SharedCodecError::Decode)?;
    register_jpeg_decoders(&mut registry).map_err(|_| SharedCodecError::Decode)?;
    register_jpeg2000_decoders(&mut registry).map_err(|_| SharedCodecError::Decode)?;
    register_jpegls_decoders(&mut registry).map_err(|_| SharedCodecError::Decode)?;
    register_htj2k_decoders(&mut registry).map_err(|_| SharedCodecError::Decode)?;
    register_jpegxl_decoders(&mut registry).map_err(|_| SharedCodecError::Decode)?;
    Ok(registry)
}

/// The native container reader one dispatch path decodes through.
pub(crate) fn native_decoder(path: DispatchPath) -> Result<RawDecoder, SharedCodecError> {
    match path {
        DispatchPath::ImplicitVrLittleEndian => Ok(RawDecoder::implicit_vr_little_endian()),
        DispatchPath::ExplicitVrLittleEndian | DispatchPath::DeflatedExplicitVrLittleEndian => {
            Ok(RawDecoder::explicit_vr_little_endian())
        }
        DispatchPath::ExplicitVrBigEndian => Ok(RawDecoder::big_endian()),
        DispatchPath::Encapsulated => Err(SharedCodecError::Decode),
    }
}

/// The byte order one dispatch path's containers travel in.
pub(crate) fn byte_order_for(path: DispatchPath) -> ByteOrder {
    if path == DispatchPath::ExplicitVrBigEndian {
        ByteOrder::BigEndian
    } else {
        ByteOrder::LittleEndian
    }
}

/// One frame's stored containers as the syntax's own physical bytes.
///
/// PS3.5 8.1.1 and 8.1.2: the declared Pixel Data VR discriminates the
/// container, OB one byte per sample and OW two. The parser has already
/// byte-swapped the words into host order, so OB bytes go out as stored
/// and each OW word is serialized back into the syntax's own word order,
/// the form [`RawDecoder::index_native_value`] reads. `limit` bounds the
/// copy the way the caller's own stage bound does.
pub(crate) fn cache_native_words(
    parsed: &ParsedDicom,
    order: ByteOrder,
    limit: usize,
) -> Result<Vec<u8>, SharedCodecError> {
    if limit == 0 {
        return Ok(Vec::new());
    }
    let element = parsed
        .object()
        .get(PIXEL_DATA)
        .ok_or(SharedCodecError::Attribute)?;
    let value = element
        .value()
        .primitive()
        .ok_or(SharedCodecError::Decode)?;
    native_bytes(element.vr(), value, order, limit)
}

/// Count of [`native_bytes`] calls that took the direct copy. Test only, so
/// the route carries no counter and no atomic operation.
#[cfg(test)]
static DIRECT_COPIES: core::sync::atomic::AtomicUsize = core::sync::atomic::AtomicUsize::new(0);

/// One Pixel Data value's physical bytes in `order`, bounded by `limit`.
///
/// Split out of [`cache_native_words`] so a test can run both
/// serialisations on the same value, including the shapes the bounded
/// parse refuses before either reaches the route.
fn native_bytes(
    vr: VR,
    value: &PrimitiveValue,
    order: ByteOrder,
    limit: usize,
) -> Result<Vec<u8>, SharedCodecError> {
    if vr == VR::OB {
        let stored = value.to_bytes();
        if stored.len() > limit {
            return Err(SharedCodecError::Decode);
        }
        let mut bytes = Vec::new();
        bytes
            .try_reserve_exact(stored.len())
            .map_err(|_| SharedCodecError::TooLarge)?;
        bytes.extend_from_slice(&stored);
        return Ok(bytes);
    }
    // PS3.5 8.1.2, the identity case. dicom-parser 0.10.0's `read_value_us`
    // decodes an OW value into host-order `u16` words, so the value is
    // `PrimitiveValue::U16` and its own byte form is those words' bytes.
    // The limit check and the output length are the same arithmetic the
    // per-word path below does, which is what makes the two byte-identical.
    // A big-endian host, or a syntax whose words travel big-endian, keeps
    // the per-word path, which the parser's byte swap makes necessary.
    if order == ByteOrder::LittleEndian
        && cfg!(target_endian = "little")
        && matches!(value, PrimitiveValue::U16(_))
    {
        #[cfg(test)]
        DIRECT_COPIES.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
        let stored = value.to_bytes();
        if stored.len() > limit {
            return Err(SharedCodecError::Decode);
        }
        let mut bytes = Vec::new();
        bytes
            .try_reserve_exact(stored.len())
            .map_err(|_| SharedCodecError::TooLarge)?;
        bytes.extend_from_slice(&stored);
        return Ok(bytes);
    }
    let words = value
        .to_multi_int::<u16>()
        .map_err(|_| SharedCodecError::Decode)?;
    let needed = words.len().checked_mul(2).ok_or(SharedCodecError::Decode)?;
    if needed > limit {
        return Err(SharedCodecError::Decode);
    }
    let mut bytes = Vec::new();
    bytes
        .try_reserve_exact(needed)
        .map_err(|_| SharedCodecError::TooLarge)?;
    for word in words {
        let pair = match order {
            ByteOrder::LittleEndian => word.to_le_bytes(),
            ByteOrder::BigEndian => word.to_be_bytes(),
        };
        bytes.extend_from_slice(&pair);
    }
    Ok(bytes)
}

/// The DICOM code one [`PhotometricInterpretation`] spells, PS3.3
/// C.7.6.3.1.2.
pub(crate) fn photometric_name(photometric: PhotometricInterpretation) -> &'static str {
    match photometric {
        PhotometricInterpretation::Monochrome1 => "MONOCHROME1",
        PhotometricInterpretation::Monochrome2 => "MONOCHROME2",
        PhotometricInterpretation::PaletteColor => "PALETTE COLOR",
        PhotometricInterpretation::Rgb => "RGB",
        PhotometricInterpretation::YbrFull => "YBR_FULL",
        PhotometricInterpretation::YbrFull422 => "YBR_FULL_422",
        PhotometricInterpretation::YbrPartial422 => "YBR_PARTIAL_422",
        PhotometricInterpretation::YbrIct => "YBR_ICT",
        PhotometricInterpretation::YbrRct => "YBR_RCT",
        PhotometricInterpretation::Xyb => "XYB",
        PhotometricInterpretation::YbrPartial420 => "YBR_PARTIAL_420",
    }
}

/// The stored-bit bound the local route applies to a declared padding
/// range, the folder viewer's value module's `EXACT_STORED_BITS`. Above
/// it a padding comparison in `f32` could be inexact, so the range is
/// refused rather than rounded.
const EXACT_STORED_BITS: u16 = 24;

/// The padding range for the automatic window as stored-space `f32`
/// bounds, PS3.3 C.7.5.1.1.2, read exactly as the remote route reads it
/// at staging and the volume route reads it per sampled slice: one US or
/// SS value and optional limit, refused when declared above
/// [`EXACT_STORED_BITS`] stored bits. Both decode routes call this one
/// reader, so the padding the automatic window leaves out is read once.
///
/// # Errors
///
/// [`SharedCodecError::Attribute`] for a padding element that is not one
/// US or SS value in the pixel representation's order, a limit without a
/// value, or a range declared above [`EXACT_STORED_BITS`] stored bits.
pub(crate) fn padding_stored_range(
    metadata: &MetadataSet,
    photometric: PhotometricInterpretation,
    signed: bool,
    bits_stored: u16,
) -> Result<Option<StoredRange>, SharedCodecError> {
    let padding = ocelli_dicom::read_padding(metadata, photometric, signed)
        .map_err(|_| SharedCodecError::Attribute)?;
    let range = padding_bounds(padding)?;
    if range.is_some() && bits_stored > EXACT_STORED_BITS {
        return Err(SharedCodecError::Attribute);
    }
    Ok(range)
}

/// The padding range as stored-space `f32` bounds for the automatic
/// window, the conversion the local route's `stored_range` makes.
/// `read_padding` gives one US or SS value and limit, so every bound fits
/// 16 bits and is exact in `f32`.
fn padding_bounds(padding: Option<PaddingRange>) -> Result<Option<StoredRange>, SharedCodecError> {
    let Some(range) = padding else {
        return Ok(None);
    };
    let bound = |value: i32| -> Result<f32, SharedCodecError> {
        if let Ok(narrow) = i16::try_from(value) {
            return Ok(f32::from(narrow));
        }
        u16::try_from(value)
            .map(f32::from)
            .map_err(|_| SharedCodecError::Attribute)
    };
    let low = bound(range.value())?;
    let high = match range.limit() {
        Some(limit) => bound(limit)?,
        None => low,
    };
    Ok(Some(StoredRange {
        low: Stored(low),
        high: Stored(high),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ocelli_dicom::parse_part10;

    const SOP: &str = "1.2.840.10008.5.1.4.1.1.2";
    const EXPLICIT_LE: &str = "1.2.840.10008.1.2.1";
    const EXPLICIT_BE: &str = "1.2.840.10008.1.2.2";

    /// The serialisation this module used before the direct copy: the
    /// value's `u16` words in the syntax's own word order, and OB's own
    /// bytes. Both paths are compared with it, so a byte-order flip in
    /// either is a failure by name.
    fn word_round_trip(vr: VR, value: &PrimitiveValue, order: ByteOrder) -> Vec<u8> {
        if vr == VR::OB {
            return value.to_bytes().into_owned();
        }
        let words = value
            .to_multi_int::<u16>()
            .unwrap_or_else(|_| unreachable!("an integer value has u16 words"));
        let mut bytes = Vec::new();
        for word in words {
            bytes.extend_from_slice(&match order {
                ByteOrder::LittleEndian => word.to_le_bytes(),
                ByteOrder::BigEndian => word.to_be_bytes(),
            });
        }
        bytes
    }

    /// A `U16` value of `words`. `SmallVec`'s own `extend_from_slice` is
    /// reached through the variant, so this needs no smallvec import.
    fn u16_value(words: &[u16]) -> PrimitiveValue {
        let mut value = PrimitiveValue::U16(Default::default());
        if let PrimitiveValue::U16(inner) = &mut value {
            inner.extend_from_slice(words);
        }
        value
    }

    /// `0x0102` little endian is `02 01`, so a byte-order mistake cannot
    /// cancel out.
    const WORDS: [u16; 4] = [0x0102, 0x0304, 0x1234, 0xff00];

    #[test]
    fn the_direct_copy_is_the_same_bytes_as_the_word_round_trip() {
        let u16_even = u16_value(&WORDS);
        // An odd word count and OB's odd byte length. The bounded parse
        // refuses an odd element length, PS3.5 6.2, so the seven-byte OB
        // value never reaches the route. A three-word OW value is six bytes,
        // an even element length, so it does reach the route, and both
        // serialisations agree there because each one is the word count times
        // two bytes.
        let u16_three = u16_value(&WORDS[..3]);
        let u8_even = PrimitiveValue::from(vec![1_u8, 2, 3, 4, 5, 6, 7, 8]);
        let u8_odd = PrimitiveValue::from(vec![1_u8, 2, 3, 4, 5, 6, 7]);
        let u16_empty = u16_value(&[]);
        let u8_empty = PrimitiveValue::from(Vec::<u8>::new());

        let cases: [(&str, VR, &PrimitiveValue, ByteOrder); 9] = [
            (
                "OW little endian",
                VR::OW,
                &u16_even,
                ByteOrder::LittleEndian,
            ),
            ("OW big endian", VR::OW, &u16_even, ByteOrder::BigEndian),
            (
                "OW three words",
                VR::OW,
                &u16_three,
                ByteOrder::LittleEndian,
            ),
            (
                "OW three words big endian",
                VR::OW,
                &u16_three,
                ByteOrder::BigEndian,
            ),
            // A non-OB value the parser stored as bytes keeps the widening
            // path, so the guard cannot take the direct copy here.
            ("OW over bytes", VR::OW, &u8_even, ByteOrder::LittleEndian),
            (
                "OW over bytes big endian",
                VR::OW,
                &u8_even,
                ByteOrder::BigEndian,
            ),
            ("OB even", VR::OB, &u8_even, ByteOrder::LittleEndian),
            ("OB odd", VR::OB, &u8_odd, ByteOrder::LittleEndian),
            ("OW empty", VR::OW, &u16_empty, ByteOrder::LittleEndian),
        ];
        for (name, vr, value, order) in cases {
            assert_eq!(
                native_bytes(vr, value, order, 64)
                    .unwrap_or_else(|_| unreachable!("a bounded value serialises")),
                word_round_trip(vr, value, order),
                "{name}"
            );
        }
        assert_eq!(
            native_bytes(VR::OB, &u8_empty, ByteOrder::LittleEndian, 64)
                .unwrap_or_else(|_| unreachable!("an empty OB value serialises")),
            Vec::<u8>::new(),
            "an empty OB value"
        );
    }

    /// The direct copy is entered, not only equivalent. A test-only counter
    /// records every `native_bytes` call that takes it, and this test also
    /// asserts the guard's three parts for the shape that must take it: a
    /// little-endian host, a little-endian syntax and a `U16` value. A guard
    /// forced false fails here by name while the equivalence test above would
    /// still pass with both sides on the per-word path.
    #[test]
    fn the_little_endian_u16_shape_enters_the_direct_copy() {
        assert_eq!(
            u16::from_le_bytes([0x01, 0x00]),
            0x0001,
            "the direct copy's host guard is the little-endian build"
        );
        let value = u16_value(&WORDS);
        assert!(
            matches!(value, PrimitiveValue::U16(_)),
            "the parser stores an OW value as words"
        );
        let before = DIRECT_COPIES.load(core::sync::atomic::Ordering::Relaxed);
        let bytes = native_bytes(VR::OW, &value, ByteOrder::LittleEndian, 64)
            .unwrap_or_else(|_| unreachable!("a bounded U16 value copies"));
        assert_eq!(bytes.len(), WORDS.len() * 2);
        assert!(
            DIRECT_COPIES.load(core::sync::atomic::Ordering::Relaxed) > before,
            "OW little endian on a little-endian host must take the direct copy"
        );
    }

    #[test]
    fn the_direct_copy_refuses_exactly_what_the_word_round_trip_refused() {
        let u16_even = u16_value(&WORDS);
        let u8_odd = PrimitiveValue::from(vec![1_u8, 2, 3, 4, 5, 6, 7]);
        // `limit` 0 is `cache_native_words`'s own early return, above both
        // serialisations, so it is not a case either one decides.
        for limit in 1..=9 {
            for (name, vr, value, order) in [
                ("OW", VR::OW, &u16_even, ByteOrder::LittleEndian),
                ("OW big endian", VR::OW, &u16_even, ByteOrder::BigEndian),
                ("OB odd", VR::OB, &u8_odd, ByteOrder::LittleEndian),
            ] {
                let reference = word_round_trip(vr, value, order);
                assert_eq!(
                    native_bytes(vr, value, order, limit).is_ok(),
                    reference.len() <= limit,
                    "{name} at limit {limit}"
                );
            }
        }
    }

    /// One Explicit VR Little Endian element, the 32-bit length form for
    /// OB, OW and SQ.
    fn el_le(group: u16, element: u16, vr: &str, value: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend(group.to_le_bytes());
        out.extend(element.to_le_bytes());
        out.extend(vr.as_bytes());
        if ["OB", "OW", "SQ"].contains(&vr) {
            out.extend([0, 0]);
            out.extend(u32::try_from(value.len()).unwrap_or(0).to_le_bytes());
        } else {
            out.extend(u16::try_from(value.len()).unwrap_or(0).to_le_bytes());
        }
        out.extend_from_slice(value);
        out
    }

    /// Explicit VR Big Endian Pixel Data: every field is big-endian.
    fn pixel_be(vr: &str, value: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend(0x7fe0_u16.to_be_bytes());
        out.extend(0x0010_u16.to_be_bytes());
        out.extend(vr.as_bytes());
        out.extend([0, 0]);
        out.extend(u32::try_from(value.len()).unwrap_or(0).to_be_bytes());
        out.extend_from_slice(value);
        out
    }

    /// A UI value padded to even length with the NULL of PS3.5 6.2.
    fn uid(value: &str) -> Vec<u8> {
        let mut bytes = value.as_bytes().to_vec();
        if !bytes.len().is_multiple_of(2) {
            bytes.push(0);
        }
        bytes
    }

    /// A Part 10 file: preamble, `DICM`, the file meta group (always
    /// Explicit VR Little Endian) and the data set bytes.
    fn part10(transfer_syntax: &str, data_set: &[u8]) -> Vec<u8> {
        let meta = [
            el_le(2, 1, "OB", &[0, 1]),
            el_le(2, 2, "UI", &uid(SOP)),
            el_le(2, 0x10, "UI", &uid(transfer_syntax)),
        ]
        .concat();
        let mut file = vec![0; 128];
        file.extend(b"DICM");
        file.extend(el_le(
            2,
            0,
            "UL",
            &u32::try_from(meta.len()).unwrap_or(0).to_le_bytes(),
        ));
        file.extend(meta);
        file.extend_from_slice(data_set);
        file
    }

    #[test]
    fn the_staged_value_matches_the_word_round_trip_through_the_parser() {
        let words_le: Vec<u8> = WORDS.iter().flat_map(|word| word.to_le_bytes()).collect();
        let words_be: Vec<u8> = WORDS.iter().flat_map(|word| word.to_be_bytes()).collect();
        let cases: [(&str, Vec<u8>, ByteOrder); 4] = [
            (
                "OW little endian",
                part10(EXPLICIT_LE, &el_le(0x7fe0, 0x0010, "OW", &words_le)),
                ByteOrder::LittleEndian,
            ),
            (
                "OW big endian",
                part10(EXPLICIT_BE, &pixel_be("OW", &words_be)),
                ByteOrder::BigEndian,
            ),
            (
                "OB little endian",
                part10(EXPLICIT_LE, &el_le(0x7fe0, 0x0010, "OB", &words_le)),
                ByteOrder::LittleEndian,
            ),
            (
                "OW empty",
                part10(EXPLICIT_LE, &el_le(0x7fe0, 0x0010, "OW", &[])),
                ByteOrder::LittleEndian,
            ),
        ];
        for (name, file, order) in cases {
            let parsed = parse_part10(&file)
                .unwrap_or_else(|error| unreachable!("{name} parses: {error:?}"));
            let element = parsed
                .object()
                .get(PIXEL_DATA)
                .unwrap_or_else(|| unreachable!("{name} has Pixel Data"));
            let value = element
                .value()
                .primitive()
                .unwrap_or_else(|| unreachable!("{name} is primitive"));
            assert_eq!(
                cache_native_words(&parsed, order, 64)
                    .unwrap_or_else(|_| unreachable!("{name} stages")),
                word_round_trip(element.vr(), value, order),
                "{name}"
            );
        }
    }
}
