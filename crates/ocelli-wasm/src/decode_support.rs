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
use ocelli_dicom::{DispatchPath, MetadataSet, PaddingRange, ParsedDicom, Tag, VR};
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
    if element.vr() == VR::OB {
        let stored = element
            .value()
            .to_bytes()
            .map_err(|_| SharedCodecError::Decode)?;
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
    let words = element
        .value()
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
