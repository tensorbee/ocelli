//! Video extraction and photometric gating fixtures, F-241.
//!
//! The stream bytes are synthetic. AC2, PS3.5 8.2 and A.4: the stream is the
//! concatenation of every Fragment after the Basic Offset Table, one Fragment
//! for a non-fragmentable syntax and any number for a fragmentable `.1` form.
//! HEVC has no `.1` UID and 2026d 8.2.11 still permits several Fragments, so
//! its extraction is the same concatenation. The Basic Offset Table's own
//! bytes are never part of the stream, and a populated table is accepted,
//! A.4 note 2.
//!
//! Expected values are the exact bytes put into the fragments, never read out
//! of the implementation.

use std::error::Error;

use dicom_core::value::{InMemFragment, PixelFragmentSequence};
use dicom_core::{DicomValue, Tag};
use ocelli_codec::video::demux;
use ocelli_codec::video::{VideoCodec, VideoContainer};
use ocelli_codec::{Capability, Registry};
use ocelli_core::Stored;
use ocelli_dicom::{
    ColourSelection, FrameOpenError, PreparedVideoError, VideoInstanceDeclarations, open_frame,
    parse_part10, prepare_parsed_video_instance, prepare_video_instance, project_metadata,
    video_stream,
};
use ocelli_pixel::PhotometricInterpretation;

/// The decoded data-set cap the wasm session supplies, the existing
/// `ocelli_wasm::MAX_BULK_BYTES` of `crates/ocelli-wasm/src/session.rs`.
/// The provider takes the caller's own policy, and this native caller names
/// the same ceiling rather than importing across the wasm edge.
const MAX_BULK_BYTES: usize = 64 * 1024 * 1024;

type TestResult = Result<(), Box<dyn Error>>;

const PIXEL_DATA: Tag = Tag(0x7FE0, 0x0010);
/// MPEG-4 AVC/H.264 High Profile / Level 4.1, PS3.5 8.2.7.
const H264_HIGH: &str = "1.2.840.10008.1.2.4.102";
/// Fragmentable MPEG-4 AVC/H.264 High Profile / Level 4.1, PS3.5 8.2.7.
const H264_HIGH_FRAGMENTABLE: &str = "1.2.840.10008.1.2.4.102.1";
/// HEVC/H.265 Main Profile / Level 5.1, PS3.5 8.2.10. No `.1` form exists,
/// yet 8.2.11 still permits the stream to arrive in several Fragments.
const HEVC_MAIN: &str = "1.2.840.10008.1.2.4.107";
/// JPEG Baseline, an image syntax.
const JPEG_BASELINE: &str = "1.2.840.10008.1.2.4.50";
/// Explicit VR Little Endian, an image syntax.
const EXPLICIT_VR_LE: &str = "1.2.840.10008.1.2.1";

fn require<T: std::fmt::Debug>(result: Result<T, impl std::fmt::Debug>) -> T {
    assert!(result.is_ok(), "{result:?}");
    let Ok(value) = result else {
        unreachable!("asserted immediately above")
    };
    value
}

/// The provider's Attribute refusal naming the tag itself.
fn attribute_at(tag: (u16, u16)) -> PreparedVideoError {
    PreparedVideoError::Attribute {
        group: tag.0,
        element: tag.1,
    }
}

/// The independent 64 by 64 H.264 identity clip, 3701 bytes, whose
/// generator and per-frame gold live beside it in the codec's fixture
/// tree. No new binary fixture is added for the provider: this is the
/// existing committed clip. Its SHA-256 is the gold's own,
/// 521ba8aafed63b63a7414a19c455eb0876d16d60673be0ef6aaf5271983080f9.
const IDENTITY_MP4: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../ocelli-codec/tests/fixtures/video/identity/identity.mp4"
);

/// A synthetic stream of twelve bytes in three even fragments of four. The
/// values are distinct per fragment, so a dropped fragment cannot hide. The
/// stream is the exact concatenation of the three, never a slice of itself.
fn stream_fragments() -> [Vec<u8>; 3] {
    [
        vec![0xA1, 0xA2, 0xA3, 0xA4],
        vec![0xB1, 0xB2, 0xB3, 0xB4],
        vec![0xC1, 0xC2, 0xC3, 0xC4],
    ]
}

fn stream_bytes() -> Vec<u8> {
    let [first, second, third] = stream_fragments();
    let mut stream = first;
    stream.extend(second);
    stream.extend(third);
    stream
}

fn text_pad(text: &str) -> Result<Vec<u8>, String> {
    let mut value = text.as_bytes().to_vec();
    if !value.len().is_multiple_of(2) {
        value.push(b' ');
    }
    Ok(value)
}

fn ui(text: &str) -> Result<Vec<u8>, String> {
    let mut value = text.as_bytes().to_vec();
    if !value.len().is_multiple_of(2) {
        value.push(0);
    }
    Ok(value)
}

fn short_le(tag: (u16, u16), vr: [u8; 2], value: &[u8]) -> Result<Vec<u8>, String> {
    if !value.len().is_multiple_of(2) {
        return Err("odd element".to_owned());
    }
    let length = u16::try_from(value.len()).map_err(|_| "element length".to_owned())?;
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&tag.0.to_le_bytes());
    bytes.extend_from_slice(&tag.1.to_le_bytes());
    bytes.extend_from_slice(&vr);
    bytes.extend_from_slice(&length.to_le_bytes());
    bytes.extend_from_slice(value);
    Ok(bytes)
}

/// One encapsulated Fragment, an Item Tag with an explicit even length.
fn fragment(value: &[u8]) -> Result<Vec<u8>, String> {
    if !value.len().is_multiple_of(2) {
        return Err("odd fragment".to_owned());
    }
    let length = u32::try_from(value.len()).map_err(|_| "fragment length".to_owned())?;
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&0xFFFE_u16.to_le_bytes());
    bytes.extend_from_slice(&0xE000_u16.to_le_bytes());
    bytes.extend_from_slice(&length.to_le_bytes());
    bytes.extend_from_slice(value);
    Ok(bytes)
}

/// The Basic Offset Table Item. An empty value is the table PS3.5 8.2.5
/// requires, and a populated one is accepted per A.4 note 2.
fn basic_offset_table(offsets: &[u32]) -> Result<Vec<u8>, String> {
    let mut value = Vec::new();
    for offset in offsets {
        value.extend_from_slice(&offset.to_le_bytes());
    }
    fragment(&value)
}

fn sequence_delimiter() -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&0xFFFE_u16.to_le_bytes());
    bytes.extend_from_slice(&0xE0DD_u16.to_le_bytes());
    bytes.extend_from_slice(&0_u32.to_le_bytes());
    bytes
}

/// The shared image attributes of a 64 by 64 video object, PS3.5 8.2.7.
fn video_attributes(photometric: &str, frames: &str) -> Result<Vec<u8>, String> {
    let mut data = Vec::new();
    data.extend(short_le(
        (0x0008, 0x0016),
        *b"UI",
        &ui("1.2.840.10008.5.1.4.1.1.7")?,
    )?);
    data.extend(short_le((0x0028, 0x0002), *b"US", &3_u16.to_le_bytes())?);
    data.extend(short_le((0x0028, 0x0004), *b"CS", &text_pad(photometric)?)?);
    data.extend(short_le((0x0028, 0x0006), *b"US", &0_u16.to_le_bytes())?);
    data.extend(short_le((0x0028, 0x0008), *b"IS", &text_pad(frames)?)?);
    data.extend(short_le((0x0028, 0x0010), *b"US", &64_u16.to_le_bytes())?);
    data.extend(short_le((0x0028, 0x0011), *b"US", &64_u16.to_le_bytes())?);
    data.extend(short_le((0x0028, 0x0100), *b"US", &8_u16.to_le_bytes())?);
    data.extend(short_le((0x0028, 0x0101), *b"US", &8_u16.to_le_bytes())?);
    data.extend(short_le((0x0028, 0x0102), *b"US", &7_u16.to_le_bytes())?);
    data.extend(short_le((0x0028, 0x0103), *b"US", &0_u16.to_le_bytes())?);
    Ok(data)
}

/// Replace one element in a built attribute block, whatever VR it currently
/// carries, so a fixture can carry a declaration the shared builder does
/// not. The element is rebuilt with the same tag and the named VR, not
/// patched in place, so lengths stay exact. Every element this builder
/// family writes is short-form explicit, so the length field is the two
/// bytes after the VR.
fn with_short_element(
    data: &[u8],
    tag: (u16, u16),
    vr: [u8; 2],
    value: &[u8],
) -> Result<Vec<u8>, String> {
    let replacement = short_le(tag, vr, value)?;
    let mut out = Vec::with_capacity(data.len() + 8);
    let mut offset = 0_usize;
    while offset < data.len() {
        let group = u16::from_le_bytes(
            data.get(offset..offset + 2)
                .ok_or("truncated element")?
                .try_into()
                .map_err(|_| "group")?,
        );
        let element = u16::from_le_bytes(
            data.get(offset + 2..offset + 4)
                .ok_or("truncated element")?
                .try_into()
                .map_err(|_| "element")?,
        );
        let length = usize::from(u16::from_le_bytes(
            data.get(offset + 6..offset + 8)
                .ok_or("truncated element")?
                .try_into()
                .map_err(|_| "length")?,
        ));
        let total = offset + 8 + length;
        if (group, element) == tag {
            out.extend_from_slice(&replacement);
        } else {
            out.extend_from_slice(data.get(offset..total).ok_or("truncated element")?);
        }
        offset = total;
    }
    Ok(out)
}

/// Replace one US attribute's value in a built attribute block.
fn with_us(data: &[u8], tag: (u16, u16), value: u16) -> Result<Vec<u8>, String> {
    with_short_element(data, tag, *b"US", &value.to_le_bytes())
}

/// Drop one element from a built attribute block, for the absent-declaration
/// fixtures.
fn without(data: &[u8], tag: (u16, u16)) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(data.len());
    let mut offset = 0_usize;
    while offset < data.len() {
        let group = u16::from_le_bytes(
            data.get(offset..offset + 2)
                .ok_or("truncated element")?
                .try_into()
                .map_err(|_| "group")?,
        );
        let element = u16::from_le_bytes(
            data.get(offset + 2..offset + 4)
                .ok_or("truncated element")?
                .try_into()
                .map_err(|_| "element")?,
        );
        let length = usize::from(u16::from_le_bytes(
            data.get(offset + 6..offset + 8)
                .ok_or("truncated element")?
                .try_into()
                .map_err(|_| "length")?,
        ));
        let total = offset + 8 + length;
        if (group, element) != tag {
            out.extend_from_slice(data.get(offset..total).ok_or("truncated element")?);
        }
        offset = total;
    }
    Ok(out)
}

/// Encapsulated Pixel Data, OB with an undefined length: the Basic Offset
/// Table, then the fragments, then the sequence delimiter.
fn encapsulated_pixel_data(table: &[u8], fragments: &[&[u8]]) -> Result<Vec<u8>, String> {
    let mut data = Vec::new();
    data.extend_from_slice(&0x7FE0_u16.to_le_bytes());
    data.extend_from_slice(&0x0010_u16.to_le_bytes());
    data.extend_from_slice(b"OB");
    data.extend_from_slice(&[0, 0]);
    data.extend_from_slice(&0xFFFF_FFFF_u32.to_le_bytes());
    data.extend_from_slice(table);
    for value in fragments {
        data.extend_from_slice(&fragment(value)?);
    }
    data.extend_from_slice(&sequence_delimiter());
    Ok(data)
}

/// Native Pixel Data, OB with a defined length: 64 by 64, three samples.
/// OB's Value Length Field is 32 bits with two reserved bytes, PS3.5 7.1.2.
fn native_pixel_data() -> Result<Vec<u8>, String> {
    long_le((0x7FE0, 0x0010), *b"OB", &vec![0_u8; 64 * 64 * 3])
}

/// Long-form element header, for the OB and other wide-VR elements whose
/// Value Length Field is 32 bits with two reserved bytes, PS3.5 7.1.2.
fn long_le(tag: (u16, u16), vr: [u8; 2], value: &[u8]) -> Result<Vec<u8>, String> {
    if !value.len().is_multiple_of(2) {
        return Err("odd element".to_owned());
    }
    let length = u32::try_from(value.len()).map_err(|_| "element length".to_owned())?;
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&tag.0.to_le_bytes());
    bytes.extend_from_slice(&tag.1.to_le_bytes());
    bytes.extend_from_slice(&vr);
    bytes.extend_from_slice(&[0, 0]);
    bytes.extend_from_slice(&length.to_le_bytes());
    bytes.extend_from_slice(value);
    Ok(bytes)
}

fn part10_with_ts(meta_instance: &str, uid: &str, data: &[u8]) -> Result<Vec<u8>, String> {
    let mut meta_body = Vec::new();
    meta_body.extend(long_le((0x0002, 0x0001), *b"OB", &[0, 1])?);
    meta_body.extend(short_le(
        (0x0002, 0x0002),
        *b"UI",
        &ui("1.2.840.10008.5.1.4.1.1.7")?,
    )?);
    meta_body.extend(short_le((0x0002, 0x0003), *b"UI", &ui(meta_instance)?)?);
    meta_body.extend(short_le((0x0002, 0x0010), *b"UI", &ui(uid)?)?);
    meta_body.extend(short_le((0x0002, 0x0012), *b"UI", &ui("2.25.2")?)?);
    let length = u32::try_from(meta_body.len()).map_err(|_| "meta length".to_owned())?;
    let mut meta = short_le((0x0002, 0x0000), *b"UL", &length.to_le_bytes())?;
    meta.extend(meta_body);
    let mut bytes = vec![0_u8; 128];
    bytes.extend_from_slice(b"DICM");
    bytes.extend(meta);
    bytes.extend_from_slice(data);
    Ok(bytes)
}

/// A video object whose whole stream is in the fragments named.
fn video_file(
    uid: &str,
    photometric: &str,
    table: &[u8],
    fragments: &[&[u8]],
) -> Result<Vec<u8>, String> {
    let mut data = video_attributes(photometric, "60")?;
    data.extend(encapsulated_pixel_data(table, fragments)?);
    part10_with_ts("2.25.1", uid, &data)
}

/// A video object whose declared attributes are `data`, with the fragments
/// named, for the declaration fixtures that need exact control.
fn video_file_custom(uid: &str, data: &[u8], fragments: &[&[u8]]) -> Result<Vec<u8>, String> {
    let mut full = data.to_vec();
    full.extend(encapsulated_pixel_data(
        &basic_offset_table(&[])?,
        fragments,
    )?);
    part10_with_ts("2.25.1", uid, &full)
}

/// A native video-attributed object, for the refusals.
fn native_file(uid: &str, photometric: &str) -> Result<Vec<u8>, String> {
    let mut data = video_attributes(photometric, "1")?;
    data.extend(native_pixel_data()?);
    part10_with_ts("2.25.1", uid, &data)
}

/// A video object whose encapsulated fragments are `fragments`, with an
/// optional (7FE0,0003) Total Length. The element is written as explicit VR
/// long-form UV with an eight-byte value, because the dictionary gives the
/// tag VR UV, dicom-dictionary-std 0.10, and a long-form VR's header is two
/// reserved bytes and a 32-bit length field, PS3.5 7.1.2.
fn video_file_with_total_length(
    fragments: &[&[u8]],
    total_length: Option<u64>,
) -> Result<Vec<u8>, String> {
    let mut data = video_attributes("YBR_PARTIAL_420", "60")?;
    if let Some(length) = total_length {
        data.extend(long_le((0x7FE0, 0x0003), *b"UV", &length.to_le_bytes())?);
    }
    data.extend(encapsulated_pixel_data(
        &basic_offset_table(&[])?,
        fragments,
    )?);
    part10_with_ts("2.25.1", H264_HIGH, &data)
}

/// The thirteen-byte stream and its A.4 pad byte: three Fragments whose
/// Item Values are four, four and six, the last Fragment's five real stream
/// bytes padded to an even six.
fn padded_stream_fragments() -> [&'static [u8]; 3] {
    [
        &[0xA1, 0xA2, 0xA3, 0xA4],
        &[0xB1, 0xB2, 0xB3, 0xB4],
        &[0xC1, 0xC2, 0xC3, 0xC4, 0xC5, 0],
    ]
}

/// Parse, project and extract, returning the exact stream bytes.
fn extracted(bytes: &[u8]) -> Result<Vec<u8>, Box<dyn Error>> {
    let parsed = require(parse_part10(bytes).map_err(|error| format!("PARSE {error}")));
    let metadata = require(project_metadata(&parsed).map_err(|error| format!("{error:?}")));
    let element = parsed
        .object()
        .get(PIXEL_DATA)
        .ok_or("no Pixel Data element")?;
    let stream = require(
        video_stream(&metadata, element.value(), parsed.transfer_syntax().uid())
            .map_err(|error| format!("{error:?}")),
    );
    Ok(stream.as_bytes().to_vec())
}

/// AC2. One Fragment for a non-fragmentable syntax and three for a
/// fragmentable `.1` form give the same bytes, the exact stream.
#[test]
fn one_fragment_and_three_fragments_give_the_same_bytes() -> TestResult {
    let [first, second, third] = stream_fragments();
    let stream = stream_bytes();

    let single = video_file(
        H264_HIGH,
        "YBR_PARTIAL_420",
        &basic_offset_table(&[])?,
        &[&stream],
    )?;
    let triple = video_file(
        H264_HIGH_FRAGMENTABLE,
        "YBR_PARTIAL_420",
        &basic_offset_table(&[])?,
        &[&first, &second, &third],
    )?;

    assert_eq!(extracted(&single)?, stream);
    assert_eq!(extracted(&triple)?, stream);
    Ok(())
}

/// AC2, the HEVC split-fragment control. DICOM 2026d PS3.5 8.2.11 permits an
/// HEVC stream to be segmented into multiple Fragments even though HEVC has
/// no fragmentable `.1` UID, so the extraction concatenates them exactly as
/// it does for a `.1` form. One Fragment and three Fragments of the same
/// stream give the same bytes, and a dropped fragment cannot hide because
/// each Fragment's bytes are distinct.
#[test]
fn hevc_splits_across_fragments_without_a_fragmentable_uid() -> TestResult {
    let [first, second, third] = stream_fragments();
    let stream = stream_bytes();

    let single = video_file(
        HEVC_MAIN,
        "YBR_PARTIAL_420",
        &basic_offset_table(&[])?,
        &[&stream],
    )?;
    let split = video_file(
        HEVC_MAIN,
        "YBR_PARTIAL_420",
        &basic_offset_table(&[])?,
        &[&first, &second, &third],
    )?;

    assert_eq!(extracted(&single)?, stream);
    assert_eq!(extracted(&split)?, stream);
    Ok(())
}

/// The Basic Offset Table's bytes are never part of the stream, populated or
/// empty, A.4 note 2.
#[test]
fn the_basic_offset_table_is_never_part_of_the_stream() -> TestResult {
    let [first, second, third] = stream_fragments();
    let stream = stream_bytes();
    // Offsets 0 and 8 point at the second and third Fragment Item Tags.
    let file = video_file(
        H264_HIGH_FRAGMENTABLE,
        "YBR_PARTIAL_420",
        &basic_offset_table(&[0, 8])?,
        &[&first, &second, &third],
    )?;
    assert_eq!(extracted(&file)?, stream);
    Ok(())
}

/// A helper for one video_stream call with the parsed object at hand.
fn try_extract(bytes: &[u8]) -> Result<Result<Vec<u8>, FrameOpenError>, Box<dyn Error>> {
    let parsed = require(parse_part10(bytes).map_err(|error| format!("PARSE {error}")));
    let metadata = require(project_metadata(&parsed).map_err(|error| format!("{error:?}")));
    let element = parsed.object().get(PIXEL_DATA).ok_or("no Pixel Data")?;
    Ok(
        video_stream(&metadata, element.value(), parsed.transfer_syntax().uid())
            .map(|stream| stream.as_bytes().to_vec()),
    )
}

/// A still image is refused by name, in both gates. A non-video transfer
/// syntax is refused before the photometric code is read, so a MONOCHROME2
/// still, which is a video photometric on the MPEG-2 syntaxes, is refused for
/// its syntax. A video transfer syntax carrying a still image's photometric
/// is refused by the photometric gate.
#[test]
fn a_still_image_is_refused_by_name() -> TestResult {
    let stream = stream_bytes();
    let jpeg = video_file(JPEG_BASELINE, "RGB", &basic_offset_table(&[])?, &[&stream])?;
    assert_eq!(
        try_extract(&jpeg)?,
        Err(FrameOpenError::NotVideoTransferSyntax)
    );
    let monochrome_still = native_file(EXPLICIT_VR_LE, "MONOCHROME2")?;
    assert_eq!(
        try_extract(&monochrome_still)?,
        Err(FrameOpenError::NotVideoTransferSyntax)
    );
    let rgb_on_video = video_file(H264_HIGH, "RGB", &basic_offset_table(&[])?, &[&stream])?;
    assert_eq!(
        try_extract(&rgb_on_video)?,
        Err(FrameOpenError::NotVideoPhotometric)
    );
    Ok(())
}

/// Native Pixel Data has no stream to extract. The parser refuses a native
/// Pixel Data under a compressed syntax before this reader sees it, so the
/// native form is reachable here only under an image syntax, whose gate
/// names the syntax rather than the pixel data form. The gate runs before
/// the form is looked at, so a still is refused for what it is.
#[test]
fn native_pixel_data_is_refused() -> TestResult {
    let file = native_file(EXPLICIT_VR_LE, "YBR_PARTIAL_420")?;
    assert_eq!(
        try_extract(&file)?,
        Err(FrameOpenError::NotVideoTransferSyntax)
    );
    Ok(())
}

/// Encapsulated Pixel Data with no fragment bytes holds no stream, and is
/// refused by name before the bytes are copied. The parser refuses the empty
/// shapes itself, a fragment of under two bytes at the item header, so the
/// value is built at the level the function takes.
#[test]
fn an_empty_fragment_list_is_refused_by_name() -> TestResult {
    let file = video_file(
        H264_HIGH,
        "YBR_PARTIAL_420",
        &basic_offset_table(&[])?,
        &[&stream_bytes()],
    )?;
    let parsed = require(parse_part10(&file).map_err(|error| format!("{error:?}")));
    let metadata = require(project_metadata(&parsed).map_err(|error| format!("{error:?}")));
    let empty = DicomValue::PixelSequence(PixelFragmentSequence::new_fragments(
        Vec::<InMemFragment>::new(),
    ));
    let result = video_stream(&metadata, &empty, H264_HIGH);
    assert_eq!(result, Err(FrameOpenError::EmptyStream));
    Ok(())
}

/// The gate is the syntax's. `YBR_PARTIAL_420` opens on every video transfer
/// syntax and refuses on the image syntaxes, tied to the registry's stream
/// answer for the same UID. The full list agreement is a unit test beside the
/// gate, and the file fixtures here ride Explicit VR Little Endian, which every
/// video syntax and every `.4.x` image syntax decodes its data set as.
#[test]
fn ybr_partial_420_opens_exactly_on_video_transfer_syntaxes() -> TestResult {
    let registry = Registry::new();
    let video = [
        "1.2.840.10008.1.2.4.100",
        "1.2.840.10008.1.2.4.100.1",
        "1.2.840.10008.1.2.4.101",
        "1.2.840.10008.1.2.4.101.1",
        "1.2.840.10008.1.2.4.102",
        "1.2.840.10008.1.2.4.102.1",
        "1.2.840.10008.1.2.4.103",
        "1.2.840.10008.1.2.4.103.1",
        "1.2.840.10008.1.2.4.104",
        "1.2.840.10008.1.2.4.104.1",
        "1.2.840.10008.1.2.4.105",
        "1.2.840.10008.1.2.4.105.1",
        "1.2.840.10008.1.2.4.106",
        "1.2.840.10008.1.2.4.106.1",
        "1.2.840.10008.1.2.4.107",
        "1.2.840.10008.1.2.4.108",
    ];
    let stream = stream_bytes();
    for uid in video {
        let file = video_file(uid, "YBR_PARTIAL_420", &fragment(&[])?, &[&stream])?;
        let parsed = require(parse_part10(&file).map_err(|error| format!("{error:?}")));
        let opened = open_frame(&parsed, 0).map_err(|error| format!("{error:?}"));
        assert_eq!(
            registry.capability(uid),
            Capability::Stream,
            "{uid} is a video syntax"
        );
        assert!(opened.is_ok(), "{uid} opens: {opened:?}");
    }
    // Two image syntaxes of both pixel-data classes refuse the same code by
    // name, the frame route's video-only refusal.
    let encapsulated_image = video_file(
        JPEG_BASELINE,
        "YBR_PARTIAL_420",
        &fragment(&[])?,
        &[&stream],
    )?;
    let parsed = require(parse_part10(&encapsulated_image).map_err(|error| format!("{error:?}")));
    assert_eq!(
        open_frame(&parsed, 0),
        Err(FrameOpenError::VideoOnlyPhotometric)
    );
    let native_image = native_file(EXPLICIT_VR_LE, "YBR_PARTIAL_420")?;
    let parsed = require(parse_part10(&native_image).map_err(|error| format!("{error:?}")));
    assert_eq!(
        open_frame(&parsed, 0),
        Err(FrameOpenError::VideoOnlyPhotometric)
    );
    Ok(())
}

/// `MONOCHROME2` for a single-component stream is a video photometric on the
/// four MPEG-2 syntaxes only, PS3.5 8.2.5 and 8.2.6. On an H.264 syntax,
/// whose section 8.2.7 requires `YBR_PARTIAL_420`, it is refused by name.
#[test]
fn monochrome2_is_video_only_on_the_mpeg2_syntaxes() -> TestResult {
    let stream = stream_bytes();
    for uid in [
        "1.2.840.10008.1.2.4.100",
        "1.2.840.10008.1.2.4.100.1",
        "1.2.840.10008.1.2.4.101",
        "1.2.840.10008.1.2.4.101.1",
    ] {
        let file = video_file(uid, "MONOCHROME2", &basic_offset_table(&[])?, &[&stream])?;
        assert_eq!(extracted(&file)?, stream, "{uid}");
    }
    let file = video_file(
        H264_HIGH,
        "MONOCHROME2",
        &basic_offset_table(&[])?,
        &[&stream],
    )?;
    assert_eq!(
        try_extract(&file)?,
        Err(FrameOpenError::NotVideoPhotometric)
    );
    Ok(())
}

/// A video object carrying a still image's photometric is refused by name
/// through `open_frame` too, which is the scan's own route, PS3.5 8.2.5 to
/// 8.2.11 naming `YBR_PARTIAL_420` and single-component `MONOCHROME2` only.
#[test]
fn open_frame_refuses_a_non_video_photometric_by_name() -> TestResult {
    let stream = stream_bytes();
    let file = video_file(H264_HIGH, "RGB", &basic_offset_table(&[])?, &[&stream])?;
    let parsed = require(parse_part10(&file).map_err(|error| format!("{error:?}")));
    assert_eq!(
        open_frame(&parsed, 0),
        Err(FrameOpenError::NotVideoPhotometric)
    );
    Ok(())
}

/// PS3.5 A.4 note 2: when (7FE0,0003) Encapsulated Pixel Data Value Total
/// Length is present, the stream is truncated to it, which drops the one pad
/// byte an odd-length stream carries. When it is absent the pad byte stays in
/// the bytes for the demuxer's own rule. The VR is UV, so the element is the
/// explicit VR long form of the fixture helper, PS3.5 7.1.2.
#[test]
fn the_total_length_truncates_an_odd_stream_and_absence_keeps_the_pad() -> TestResult {
    // A thirteen-byte stream: three Fragments of four, four and five real
    // bytes, the last one odd, so its A.4 pad byte makes the Item Values
    // four, four and six, fourteen in all.
    let fragments = padded_stream_fragments();
    let padded: Vec<u8> = fragments.concat();
    let mut stream = padded.clone();
    stream.pop();
    // Present: the pad byte is dropped and the stream is the thirteen bytes,
    // four and four and five.
    let file = video_file_with_total_length(&fragments, Some(13))?;
    assert_eq!(extracted(&file)?, stream);
    // Absent: the pad byte stays, because the demuxer owns the rule.
    let file = video_file_with_total_length(&fragments, None)?;
    assert_eq!(extracted(&file)?, padded);
    Ok(())
}

/// A Total Length of the bytes themselves, a writer that counted the pad
/// byte, is accepted and leaves the pad byte for the demuxer's rule.
#[test]
fn a_total_length_of_the_whole_value_keeps_the_pad() -> TestResult {
    let fragments = padded_stream_fragments();
    // Four and four and six: the thirteen stream bytes and the pad byte.
    let file = video_file_with_total_length(&fragments, Some(14))?;
    assert_eq!(extracted(&file)?, fragments.concat());
    Ok(())
}

/// A Total Length that accounts for neither the bytes nor the bytes without
/// their one trailing zero pad byte is refused naming the tag, because a
/// silent truncate would cut an arbitrary amount and a silent ignore would
/// return a stream the writer did not declare. So are a value one short of
/// the bytes whose last byte is no zero pad, the non-conformant UL the draft
/// read, and a UV of two values.
#[test]
fn a_total_length_that_accounts_for_nothing_is_refused_by_name() -> TestResult {
    let attribute = FrameOpenError::Attribute {
        group: 0x7FE0,
        element: 0x0003,
    };
    let fragments = padded_stream_fragments();
    // Two short of the fourteen bytes: neither the bytes nor the bytes
    // without their one pad.
    let file = video_file_with_total_length(&fragments, Some(12))?;
    assert_eq!(try_extract(&file)?, Err(attribute));
    // One past the bytes.
    let file = video_file_with_total_length(&fragments, Some(15))?;
    assert_eq!(try_extract(&file)?, Err(attribute));
    // Thirteen of fourteen bytes whose last is no zero pad: the writer's
    // count contradicts the bytes.
    let hard: [&[u8]; 3] = [
        &[0xA1, 0xA2, 0xA3, 0xA4],
        &[0xB1, 0xB2, 0xB3, 0xB4],
        &[0xC1, 0xC2, 0xC3, 0xC4, 0xC5, 0xC6],
    ];
    let file = video_file_with_total_length(&hard, Some(13))?;
    assert_eq!(try_extract(&file)?, Err(attribute));

    // UL is not the element this reader reads, and a UV of two values is not
    // one length.
    let mut data = video_attributes("YBR_PARTIAL_420", "60")?;
    data.extend(short_le((0x7FE0, 0x0003), *b"UL", &13_u32.to_le_bytes())?);
    data.extend(encapsulated_pixel_data(
        &basic_offset_table(&[])?,
        &fragments,
    )?);
    let file = part10_with_ts("2.25.1", H264_HIGH, &data)?;
    assert_eq!(try_extract(&file)?, Err(attribute));
    let mut data = video_attributes("YBR_PARTIAL_420", "60")?;
    let mut two = 13_u64.to_le_bytes().to_vec();
    two.extend_from_slice(&14_u64.to_le_bytes());
    data.extend(long_le((0x7FE0, 0x0003), *b"UV", &two)?);
    data.extend(encapsulated_pixel_data(
        &basic_offset_table(&[])?,
        &fragments,
    )?);
    let file = part10_with_ts("2.25.1", H264_HIGH, &data)?;
    assert_eq!(try_extract(&file)?, Err(attribute));
    Ok(())
}

/// A present but empty (7FE0,0003) is the absent element, not a refusal.
/// PS3.3 C.7.6.6 and C.7.6.16 give the element Type 3, and PS3.5 7.4.5 says
/// a zero length Type 3 Data Element means precisely the same as the
/// element being absent from the Data Set, so the pad byte stays in the
/// bytes exactly as it does when the element is not written at all.
#[test]
fn an_empty_total_length_is_the_absent_element() -> TestResult {
    let fragments = padded_stream_fragments();
    let mut data = video_attributes("YBR_PARTIAL_420", "60")?;
    data.extend(long_le((0x7FE0, 0x0003), *b"UV", &[])?);
    data.extend(encapsulated_pixel_data(
        &basic_offset_table(&[])?,
        &fragments,
    )?);
    let file = part10_with_ts("2.25.1", H264_HIGH, &data)?;
    assert_eq!(extracted(&file)?, fragments.concat());
    Ok(())
}

/// The prepared stream of one Part 10 instance, or its typed refusal.
fn try_prepare(
    bytes: &[u8],
) -> Result<Result<PreparedInstance, PreparedVideoError>, Box<dyn Error>> {
    let parsed = parse_part10(bytes).map_err(|error| format!("PARSE {error}"))?;
    let prepared = prepare_parsed_video_instance(&parsed).map(|prepared| PreparedInstance {
        stream: prepared.stream().as_bytes().to_vec(),
        uid: prepared.transfer_syntax_uid().to_owned(),
        bits_stored: prepared.bits_stored(),
        declarations: prepared.declarations(),
    });
    Ok(prepared)
}

/// The owned facts one preparation returns, narrowed for assertions.
#[derive(Debug, PartialEq)]
struct PreparedInstance {
    stream: Vec<u8>,
    uid: String,
    bits_stored: u16,
    declarations: VideoInstanceDeclarations,
}

/// AC2 to AC11 composition. The provider extracts the exact stream through
/// the same A.4 policy, reports the object's own UID and Bits Stored, and
/// the declarations are the ones the object carries. One Fragment and three
/// Fragments prepare identically, including the distinctive final-fragment
/// bytes a dropped Fragment would lose.
#[test]
fn preparation_extracts_the_stream_and_the_objects_own_declarations() -> TestResult {
    let [first, second, third] = stream_fragments();
    let stream = stream_bytes();

    let single = video_file(
        H264_HIGH,
        "YBR_PARTIAL_420",
        &basic_offset_table(&[])?,
        &[&stream],
    )?;
    let triple = video_file(
        H264_HIGH_FRAGMENTABLE,
        "YBR_PARTIAL_420",
        &basic_offset_table(&[])?,
        &[&first, &second, &third],
    )?;

    let prepared_single = require(try_prepare(&single)?);
    assert_eq!(prepared_single.stream, stream);
    assert_eq!(prepared_single.uid, H264_HIGH);
    assert_eq!(
        prepared_single.declarations,
        VideoInstanceDeclarations {
            rows: 64,
            columns: 64,
            number_of_frames: 60,
            planar_configuration: Some(0),
            bits_allocated: 8,
            samples_per_pixel: 3,
        }
    );
    let prepared_triple = require(try_prepare(&triple)?);
    assert_eq!(prepared_triple.stream, stream);
    // The UID is the parsed object's own, so the fragmentable form reports
    // its own UID, never the non-fragmentable one.
    assert_eq!(prepared_triple.uid, H264_HIGH_FRAGMENTABLE);
    assert_eq!(prepared_triple.declarations, prepared_single.declarations);
    Ok(())
}

/// The bounded entry refuses a body whose decoded data set exceeds the
/// caller's cap, naming the parse class, and the same body prepares under a
/// cap that admits it. The cap is the caller's own policy, not a new budget.
#[test]
fn the_callers_own_decoded_dataset_cap_bounds_preparation() -> TestResult {
    let stream = stream_bytes();
    let file = video_file(
        H264_HIGH,
        "YBR_PARTIAL_420",
        &basic_offset_table(&[])?,
        &[&stream],
    )?;
    // The data set is under two hundred bytes, so the small cap refuses.
    assert_eq!(
        prepare_video_instance(&file, 32).err(),
        Some(PreparedVideoError::Parse(
            ocelli_dicom::ParseError::SizeLimit
        ))
    );
    assert!(prepare_video_instance(&file, 4096).is_ok());
    Ok(())
}

/// A recognised still-image transfer syntax refuses through the existing
/// NotVideo gate even though its photometric text is video-like, and an
/// unknown file-meta UID is a parse refusal the provider names, never a
/// fallback parse.
#[test]
fn a_still_image_and_an_unknown_syntax_are_refused_by_name() -> TestResult {
    let stream = stream_bytes();
    let jpeg = video_file(
        JPEG_BASELINE,
        "YBR_PARTIAL_420",
        &basic_offset_table(&[])?,
        &[&stream],
    )?;
    assert_eq!(
        try_prepare(&jpeg)?,
        Err(PreparedVideoError::NotVideoTransferSyntax)
    );
    // An unknown meta UID fails in the parser first. The typed error carries
    // the parser's own class and no UID text.
    let unknown = part10_with_ts(
        "2.25.1",
        "9.9.9.9",
        &video_attributes("YBR_PARTIAL_420", "60")?,
    )?;
    assert_eq!(
        prepare_video_instance(&unknown, 4096).err(),
        Some(PreparedVideoError::Parse(
            ocelli_dicom::ParseError::UnknownTransferSyntax
        ))
    );
    Ok(())
}

/// Native and empty Pixel Data are named extraction failures. Native is
/// unreachable under a video syntax because the parser refuses it first, so
/// the native form rides an image syntax and is refused there; the missing
/// top-level Pixel Data is the provider's own named failure.
#[test]
fn native_and_missing_pixel_data_are_named_failures() -> TestResult {
    let native = native_file(EXPLICIT_VR_LE, "YBR_PARTIAL_420")?;
    assert_eq!(
        try_prepare(&native)?,
        Err(PreparedVideoError::NotVideoTransferSyntax)
    );
    // No Pixel Data element at all.
    let data = video_attributes("YBR_PARTIAL_420", "60")?;
    let file = part10_with_ts("2.25.1", H264_HIGH, &data)?;
    assert_eq!(
        try_prepare(&file)?,
        Err(PreparedVideoError::NotEncapsulated)
    );
    Ok(())
}

/// Each required declaration refuses by name when absent, malformed or
/// impossible, PS3.3 C.7.6.3.3 and C.7.6.6. The tag in the error is the
/// declaration's own, and no fixture mirrors the provider's internals: the
/// expected refusal follows from the standard's Type rules.
#[test]
fn every_required_declaration_refuses_by_name_when_unusable() -> TestResult {
    let stream = stream_bytes();
    let fragments: [&[u8]; 1] = [&stream];
    let attribute = |tag: (u16, u16)| {
        Ok::<PreparedVideoError, Box<dyn Error>>(PreparedVideoError::Attribute {
            group: tag.0,
            element: tag.1,
        })
    };
    type Mutation = fn(&[u8]) -> Result<Vec<u8>, String>;
    let cases: [((u16, u16), Mutation); 9] = [
        ((0x0028, 0x0002), |d| without(d, (0x0028, 0x0002))),
        ((0x0028, 0x0006), |d| without(d, (0x0028, 0x0006))),
        ((0x0028, 0x0008), |d| without(d, (0x0028, 0x0008))),
        ((0x0028, 0x0010), |d| without(d, (0x0028, 0x0010))),
        ((0x0028, 0x0011), |d| without(d, (0x0028, 0x0011))),
        ((0x0028, 0x0100), |d| without(d, (0x0028, 0x0100))),
        ((0x0028, 0x0101), |d| without(d, (0x0028, 0x0101))),
        ((0x0028, 0x0102), |d| without(d, (0x0028, 0x0102))),
        ((0x0028, 0x0103), |d| without(d, (0x0028, 0x0103))),
    ];
    for (tag, mutate) in cases {
        let data = mutate(&video_attributes("YBR_PARTIAL_420", "60")?)?;
        let file = video_file_custom(H264_HIGH, &data, &fragments)?;
        assert_eq!(try_prepare(&file)?, Err(attribute(tag)?), "absent {tag:?}");
    }
    // A zero Rows and a zero Columns are impossible declarations.
    let zero_rows = with_us(
        &video_attributes("YBR_PARTIAL_420", "60")?,
        (0x0028, 0x0010),
        0,
    )?;
    let file = video_file_custom(H264_HIGH, &zero_rows, &fragments)?;
    assert_eq!(try_prepare(&file)?, Err(attribute((0x0028, 0x0010))?));
    // Number of Frames malformed, multi-valued, zero and negative are
    // declaration refusals, never sample counts.
    for frames in ["", "0", "-4", "sixty", "60\\61"] {
        let mut data = video_attributes("YBR_PARTIAL_420", frames)?;
        if frames.is_empty() {
            // An empty IS value is a zero-length element.
            data = without(&data, (0x0028, 0x0008))?;
            data.extend(short_le((0x0028, 0x0008), *b"IS", &[])?);
        }
        let file = video_file_custom(H264_HIGH, &data, &fragments)?;
        assert_eq!(
            try_prepare(&file)?,
            Err(attribute((0x0028, 0x0008))?),
            "frames {frames:?}"
        );
    }
    Ok(())
}

/// A signed-colour declaration is an unsupported layout, because the
/// current video conversion accepts unsigned input, PS3.5 8.2.7. The
/// shared StoredBits validator's three failure classes each name the
/// attribute they actually read, C.7.6.3.3: an unsupported container width
/// names Bits Allocated, an impossible stored width names Bits Stored, and
/// a High Bit that is not Bits Stored minus one names High Bit. A value
/// that fails the checked conversion into the shared validator's own width
/// names the same tag as the same attribute's shared validation failure,
/// so the named attribute does not move with the value's numeric range.
#[test]
fn signed_colour_and_impossible_bit_layouts_are_named_layout_refusals() -> TestResult {
    let stream = stream_bytes();
    let fragments: [&[u8]; 1] = [&stream];
    let base = video_attributes("YBR_PARTIAL_420", "60")?;
    let signed = with_us(&base, (0x0028, 0x0103), 1)?;
    let file = video_file_custom(H264_HIGH, &signed, &fragments)?;
    assert_eq!(try_prepare(&file)?, Err(attribute_at((0x0028, 0x0103))));
    // Bits Allocated 12 is not a supported container width.
    let allocated = with_us(&base, (0x0028, 0x0100), 12)?;
    let file = video_file_custom(H264_HIGH, &allocated, &fragments)?;
    assert_eq!(try_prepare(&file)?, Err(attribute_at((0x0028, 0x0100))));
    // Bits Allocated 300 fails the checked conversion into the shared
    // validator's 8-bit width and still names Bits Allocated.
    let allocated = with_us(&base, (0x0028, 0x0100), 300)?;
    let file = video_file_custom(H264_HIGH, &allocated, &fragments)?;
    assert_eq!(try_prepare(&file)?, Err(attribute_at((0x0028, 0x0100))));
    // Bits Stored 0 is an impossible stored width.
    let stored = with_us(&base, (0x0028, 0x0101), 0)?;
    let file = video_file_custom(H264_HIGH, &stored, &fragments)?;
    assert_eq!(try_prepare(&file)?, Err(attribute_at((0x0028, 0x0101))));
    // Bits Stored 9 does not fit the 8-bit container.
    let stored = with_us(&base, (0x0028, 0x0101), 9)?;
    let file = video_file_custom(H264_HIGH, &stored, &fragments)?;
    assert_eq!(try_prepare(&file)?, Err(attribute_at((0x0028, 0x0101))));
    // High Bit 6 with Bits Stored 8 is not a right-aligned layout,
    // C.7.6.3.3's High Bit = Bits Stored - 1, and names High Bit.
    let high = with_us(&base, (0x0028, 0x0102), 6)?;
    let file = video_file_custom(H264_HIGH, &high, &fragments)?;
    assert_eq!(try_prepare(&file)?, Err(attribute_at((0x0028, 0x0102))));
    // High Bit 256 fails the checked conversion into the shared validator's
    // 8-bit width and names High Bit too, the same attribute the in-range
    // shared validation failure names.
    let high = with_us(&base, (0x0028, 0x0102), 256)?;
    let file = video_file_custom(H264_HIGH, &high, &fragments)?;
    assert_eq!(try_prepare(&file)?, Err(attribute_at((0x0028, 0x0102))));
    Ok(())
}

/// Each required pixel description scalar is read with exact VR and VM1,
/// C.7.6.3.3, so a wrong VR, an empty value and a two-valued one each
/// refuse naming that scalar's own tag. The signed 16-bit form carries the
/// same two bytes as the US form, so its refusal is the VR's, and the
/// empty and two-value US forms are VR-correct shapes the VM1 rule
/// refuses. The expected refusals follow from the standard's Type and
/// representation rules, not from the implementation.
#[test]
fn every_required_us_scalar_refuses_wrong_vr_empty_and_two_values() -> TestResult {
    let stream = stream_bytes();
    let fragments: [&[u8]; 1] = [&stream];
    let scalars: [(u16, u16, u16); 8] = [
        (0x0028, 0x0002, 3),
        (0x0028, 0x0006, 0),
        (0x0028, 0x0010, 64),
        (0x0028, 0x0011, 64),
        (0x0028, 0x0100, 8),
        (0x0028, 0x0101, 8),
        (0x0028, 0x0102, 7),
        (0x0028, 0x0103, 0),
    ];
    for (group, element, value) in scalars {
        let tag = (group, element);
        let base = video_attributes("YBR_PARTIAL_420", "60")?;
        // A signed 16-bit declaration of the same two bytes is not US.
        let wrong_vr = with_short_element(&base, tag, *b"SS", &value.to_le_bytes())?;
        let file = video_file_custom(H264_HIGH, &wrong_vr, &fragments)?;
        assert_eq!(
            try_prepare(&file)?,
            Err(attribute_at(tag)),
            "wrong VR {tag:?}"
        );
        // A zero-length US value is the VM0 shape, not a usable scalar.
        let empty = with_short_element(&base, tag, *b"US", &[])?;
        let file = video_file_custom(H264_HIGH, &empty, &fragments)?;
        assert_eq!(try_prepare(&file)?, Err(attribute_at(tag)), "empty {tag:?}");
        // Two US values is the VM2 shape, not the required VM1.
        let mut two = value.to_le_bytes().to_vec();
        two.extend_from_slice(&value.to_le_bytes());
        let two_values = with_short_element(&base, tag, *b"US", &two)?;
        let file = video_file_custom(H264_HIGH, &two_values, &fragments)?;
        assert_eq!(
            try_prepare(&file)?,
            Err(attribute_at(tag)),
            "two values {tag:?}"
        );
    }
    Ok(())
}

/// Number of Frames is one positive IS value in the signed32 range,
/// C.7.6.6. A US declaration is a wrong VR for the required IS, and
/// 2147483648 overflows the signed32 IS range, both refused naming
/// (0028,0008) and never read as sample counts. The empty, zero, negative,
/// malformed and multi-valued shapes are the existing controls above.
#[test]
fn number_of_frames_refuses_a_wrong_vr_and_an_overflow() -> TestResult {
    let stream = stream_bytes();
    let fragments: [&[u8]; 1] = [&stream];
    let base = video_attributes("YBR_PARTIAL_420", "60")?;
    // The US form of sixty is a wrong VR for the required IS.
    let wrong_vr = with_short_element(&base, (0x0028, 0x0008), *b"US", &60_u16.to_le_bytes())?;
    let file = video_file_custom(H264_HIGH, &wrong_vr, &fragments)?;
    assert_eq!(try_prepare(&file)?, Err(attribute_at((0x0028, 0x0008))));
    // One past the signed32 range the IS value parser accepts.
    let overflow = with_short_element(&base, (0x0028, 0x0008), *b"IS", &text_pad("2147483648")?)?;
    let file = video_file_custom(H264_HIGH, &overflow, &fragments)?;
    assert_eq!(try_prepare(&file)?, Err(attribute_at((0x0028, 0x0008))));
    Ok(())
}

/// Rows and Columns must be nonzero, C.7.6.3.3. A zero Columns alone names
/// Columns, and a Rows and Columns both zero names one of the two dimension
/// tags, the dimension class of refusal rather than a bit-layout or sample
/// count refusal. The zero Rows alone case is the existing control above.
#[test]
fn zero_dimensions_refuse_by_their_own_tags() -> TestResult {
    let stream = stream_bytes();
    let fragments: [&[u8]; 1] = [&stream];
    let base = video_attributes("YBR_PARTIAL_420", "60")?;
    let zero_columns = with_us(&base, (0x0028, 0x0011), 0)?;
    let file = video_file_custom(H264_HIGH, &zero_columns, &fragments)?;
    assert_eq!(try_prepare(&file)?, Err(attribute_at((0x0028, 0x0011))));
    let both = with_us(&with_us(&base, (0x0028, 0x0010), 0)?, (0x0028, 0x0011), 0)?;
    let file = video_file_custom(H264_HIGH, &both, &fragments)?;
    match try_prepare(&file)? {
        Err(PreparedVideoError::Attribute {
            group: 0x0028,
            element: 0x0010 | 0x0011,
        }) => {}
        other => return Err(format!("both dimensions zero: {other:?}").into()),
    }
    Ok(())
}

/// An unsupported sample layout refuses naming Samples per Pixel, through
/// the shared SampleLayout validator's own contract: two samples under the
/// three-sample YBR_PARTIAL_420 the H.264 sections declare, PS3.5 8.2.7,
/// and three samples under the single-component MONOCHROME2 an MPEG-2
/// syntax permits, PS3.5 8.2.5.
#[test]
fn unsupported_sample_layouts_refuse_naming_samples_per_pixel() -> TestResult {
    let stream = stream_bytes();
    let fragments: [&[u8]; 1] = [&stream];
    let two = with_us(
        &video_attributes("YBR_PARTIAL_420", "60")?,
        (0x0028, 0x0002),
        2,
    )?;
    let file = video_file_custom(H264_HIGH, &two, &fragments)?;
    assert_eq!(try_prepare(&file)?, Err(attribute_at((0x0028, 0x0002))));
    let three = with_us(&video_attributes("MONOCHROME2", "60")?, (0x0028, 0x0002), 3)?;
    let file = video_file_custom("1.2.840.10008.1.2.4.100", &three, &fragments)?;
    assert_eq!(try_prepare(&file)?, Err(attribute_at((0x0028, 0x0002))));
    Ok(())
}

/// A valid monochrome MPEG-2 object prepares and reports its declarations,
/// so its open reaches the existing MPEG-2 refusal3 in the stream route
/// rather than a newly invented colour gate, PS3.5 8.2.5.
#[test]
fn a_monochrome_mpeg2_object_prepares_to_the_existing_mpeg2_refusal() -> TestResult {
    let stream = stream_bytes();
    let mut data = video_attributes("MONOCHROME2", "60")?;
    // One sample: no Planar Configuration is required, C.7.6.3.3's condition.
    data = without(&data, (0x0028, 0x0006))?;
    data = with_us(&data, (0x0028, 0x0002), 1)?;
    let file = video_file_custom("1.2.840.10008.1.2.4.100", &data, &[&stream])?;
    let prepared = require(try_prepare(&file)?);
    assert_eq!(prepared.declarations.samples_per_pixel, 1);
    assert_eq!(prepared.declarations.planar_configuration, None);
    Ok(())
}

/// Valid HEVC Main10 preparation yields Bits Stored 10 and reports the
/// declarations, without claiming any browser availability for the depth,
/// PS3.5 8.2.11's 16/10/9.
#[test]
fn a_hevc_main10_declaration_prepares_with_bits_stored_ten() -> TestResult {
    let stream = stream_bytes();
    let mut data = video_attributes("YBR_PARTIAL_420", "60")?;
    data = with_us(&data, (0x0028, 0x0100), 16)?;
    data = with_us(&data, (0x0028, 0x0101), 10)?;
    data = with_us(&data, (0x0028, 0x0102), 9)?;
    let file = video_file_custom("1.2.840.10008.1.2.4.108", &data, &[&stream])?;
    let prepared = require(try_prepare(&file)?);
    assert_eq!(prepared.bits_stored, 10);
    assert_eq!(prepared.declarations.bits_allocated, 16);
    Ok(())
}

/// A usable but non-fixed declaration is a diagnostic the caller reports,
/// never an admission refusal: Allocated16,Stored8,High7 is internally
/// valid and the 8-bit stream decodes normally, and a Planar1 declaration
/// never reinterprets the stream, PS3.5 8.2.7 and 8.2.8.
#[test]
fn readable_declaration_discrepancies_prepare_without_a_refusal() -> TestResult {
    let stream = stream_bytes();
    let fragments: [&[u8]; 1] = [&stream];
    // Allocated 16, Stored 8, High Bit 7 on an H.264 syntax.
    let data = with_us(
        &video_attributes("YBR_PARTIAL_420", "60")?,
        (0x0028, 0x0100),
        16,
    )?;
    let file = video_file_custom(H264_HIGH, &data, &fragments)?;
    let prepared = require(try_prepare(&file)?);
    assert_eq!(prepared.declarations.bits_allocated, 16);
    // Planar Configuration 1 is recorded and never changes the extraction.
    let planar = with_us(
        &video_attributes("YBR_PARTIAL_420", "60")?,
        (0x0028, 0x0006),
        1,
    )?;
    let file = video_file_custom(H264_HIGH, &planar, &fragments)?;
    let prepared = require(try_prepare(&file)?);
    assert_eq!(prepared.declarations.planar_configuration, Some(1));
    assert_eq!(prepared.stream, stream);
    Ok(())
}

/// The provider's link to the stream route: the registry's own answer for
/// the object's UID. A Stream capability is what routes a prepared stream
/// to the video demuxer, so this gate ties the provider's UID report to
/// that route. It answers which demuxer family the UID selects and inspects
/// no stream byte. It is not a demux or decode result: the actual demux of
/// the prepared stream is proven against the independent identity payload
/// in `the_identity_payload_prepares_byte_identically_and_demuxes`, and
/// browser WebCodecs decode remains a separately owned later obligation.
#[test]
fn the_prepared_uid_is_a_registered_stream_capability() -> TestResult {
    let registry = Registry::new();
    let stream = stream_bytes();
    let file = video_file(
        H264_HIGH,
        "YBR_PARTIAL_420",
        &basic_offset_table(&[])?,
        &[&stream],
    )?;
    let prepared = require(try_prepare(&file)?);
    assert_eq!(
        registry.capability(&prepared.uid),
        Capability::Stream,
        "{} is the parsed object's own UID",
        prepared.uid
    );
    Ok(())
}

/// The approved real-stream composition, PS3.5 8.2.7 and A.4: the existing
/// independent 3701-byte 64 by 64 H.264 identity MP4 is wrapped in one
/// Fragment on the non-fragmentable `.102` syntax and in three nonempty
/// even Fragments on the fragmentable `.102.1` syntax, each form carrying
/// the odd payload's one A.4 final zero pad in its last Fragment and a
/// (7FE0,0003) UV Total Length of the 3701 real bytes. The prepared stream
/// is byte-identical to the clip in both forms, so no pad byte sits inside
/// the logical stream, and the production `ocelli_codec::video::demux`
/// result for each prepared stream is the exact table the clip itself
/// demuxes to: the same container, configuration and all sixty samples,
/// visible extent 64 by 64. This proves native demux of the composed
/// stream. It is not a browser WebCodecs decode claim, which remains owed
/// later, and the arbitrary twelve-byte unit fixtures above stay the
/// extraction controls for fragment-level discrimination.
#[test]
fn the_identity_payload_prepares_byte_identically_and_demuxes() -> TestResult {
    let identity =
        std::fs::read(IDENTITY_MP4).map_err(|error| format!("identity fixture: {error}"))?;
    assert_eq!(identity.len(), 3701, "the gold's own odd byte count");
    let table = basic_offset_table(&[])?;
    let total_length = long_le((0x7FE0, 0x0003), *b"UV", &3701_u64.to_le_bytes())?;

    // One Fragment: the whole payload plus its one final zero pad, an even
    // 3702-byte Item Value whose pad the Total Length trims.
    let mut padded = identity.clone();
    padded.push(0);
    let mut data = video_attributes("YBR_PARTIAL_420", "60")?;
    data.extend(total_length.clone());
    data.extend(encapsulated_pixel_data(&table, &[&padded])?);
    let single = part10_with_ts("2.25.1", H264_HIGH, &data)?;
    let prepared_single = require(try_prepare(&single)?);

    // Three nonempty even Fragments: 1400, 1400 and the odd 901-byte
    // remainder with its own final pad. The pad sits only in the last
    // Fragment, so no interior byte is added to the logical stream.
    let first = identity.get(..1400).ok_or("identity split")?;
    let second = identity.get(1400..2800).ok_or("identity split")?;
    let mut third = identity.get(2800..).ok_or("identity split")?.to_vec();
    third.push(0);
    let mut data = video_attributes("YBR_PARTIAL_420", "60")?;
    data.extend(total_length);
    data.extend(encapsulated_pixel_data(&table, &[first, second, &third])?);
    let triple = part10_with_ts("2.25.1", H264_HIGH_FRAGMENTABLE, &data)?;
    let prepared_triple = require(try_prepare(&triple)?);

    // Exact byte equality with the independent payload, both forms.
    assert_eq!(prepared_single.stream, identity, "one Fragment");
    assert_eq!(prepared_triple.stream, identity, "three Fragments");
    assert_eq!(prepared_single.declarations, prepared_triple.declarations);

    // The actual production demux: each prepared stream demuxes exactly as
    // the clip itself does, and the table is the meaningful identity
    // comparison, configuration and samples included.
    let reference = demux(&identity, VideoCodec::H264)?;
    assert_eq!(demux(&prepared_single.stream, VideoCodec::H264)?, reference);
    assert_eq!(demux(&prepared_triple.stream, VideoCodec::H264)?, reference);
    assert_eq!(reference.container(), VideoContainer::Mp4);
    assert_eq!(reference.samples().len(), 60, "the gold's own frame count");
    let visible = reference.codec_config().visible_size;
    assert_eq!(visible.width, 64, "the generator's own visible width");
    assert_eq!(visible.height, 64, "the generator's own visible height");

    // The public bounded entry, on the same encoded file bytes: the full
    // end-to-end replay of the one-Fragment form, parse through the same
    // extraction, UID report, Bits Stored and declarations, with a cap the
    // fixture's own data set fits. This is the second half of the
    // composition above, not a new provider, and the extraction half is
    // separately bounded in `the_callers_own_decoded_dataset_cap_bounds_
    // preparation`.
    let direct = require(
        prepare_video_instance(&single, MAX_BULK_BYTES).map(|prepared| PreparedInstance {
            stream: prepared.stream().as_bytes().to_vec(),
            uid: prepared.transfer_syntax_uid().to_owned(),
            bits_stored: prepared.bits_stored(),
            declarations: prepared.declarations(),
        }),
    );
    assert_eq!(direct, prepared_single, "the public bounded entry");
    Ok(())
}

// F-241 DICOMweb native video composition, bounded CPU checkpoint. The
// composed response reaches the actual `prepare_parsed_video_instance`
// preparation, never a mock. The identity UIDs are synthetic and hand
// encoded, per PS3.5 9.1 and 6.2.

use ocelli_dicom::{
    ExpectedIdentityError, ExpectedInstanceIdentity, PreparedVideoInstance, SourceResponseLimits,
    VIDEO_INSTANCE_LIMITS, VideoComposeError, VideoInstanceRequest, VideoResponseRepresentation,
    compose_video_instance,
};

/// The synthetic identity triple every composition fixture uses. All three
/// are odd length, so the builders carry the one-NUL pad, PS3.5 6.2.
const STUDY_UID: &str = "2.25.101";
const SERIES_UID: &str = "2.25.102";
const INSTANCE_UID: &str = "2.25.103";

/// The requested triple as the composition fixture's caller holds it.
fn expected_identity() -> ExpectedInstanceIdentity {
    ExpectedInstanceIdentity {
        study_uid: STUDY_UID.to_owned(),
        series_uid: SERIES_UID.to_owned(),
        instance_uid: INSTANCE_UID.to_owned(),
    }
}

/// The composition request for one representation and the standard triple.
fn compose_request(representation: VideoResponseRepresentation) -> VideoInstanceRequest {
    VideoInstanceRequest {
        representation,
        expected: expected_identity(),
    }
}

/// Insert the Study, Series and SOP Instance identity elements after the
/// data set's first element, the SOP Class (0008,0016) the shared builder
/// writes first, so the tags stay ascending, PS3.5 7.1.
fn with_instance_identity(
    data: &[u8],
    study: &str,
    series: &str,
    instance: &str,
) -> Result<Vec<u8>, String> {
    let first_length = usize::from(u16::from_le_bytes(
        data.get(6..8)
            .ok_or("truncated element")?
            .try_into()
            .map_err(|_| "length")?,
    ));
    let after_sop_class = 8 + first_length;
    let mut out = Vec::with_capacity(data.len() + 96);
    out.extend_from_slice(data.get(..after_sop_class).ok_or("truncated element")?);
    out.extend(short_le((0x0008, 0x0018), *b"UI", &ui(instance)?)?);
    out.extend(short_le((0x0020, 0x000D), *b"UI", &ui(study)?)?);
    out.extend(short_le((0x0020, 0x000E), *b"UI", &ui(series)?)?);
    out.extend_from_slice(data.get(after_sop_class..).ok_or("truncated element")?);
    Ok(out)
}

/// A synthetic video instance whose attributes `data` already carry the
/// identity elements, whose File Meta SOP Instance UID is `meta_instance`,
/// and whose stream is the fragments named.
fn identity_video_file(
    ts_uid: &str,
    meta_instance: &str,
    data: &[u8],
    fragments: &[&[u8]],
) -> Result<Vec<u8>, String> {
    let mut full = data.to_vec();
    full.extend(encapsulated_pixel_data(
        &basic_offset_table(&[])?,
        fragments,
    )?);
    part10_with_ts(meta_instance, ts_uid, &full)
}

/// The standard identity video file: the shared 64 by 64 attributes with the
/// identity triple inserted, and the twelve-byte synthetic stream.
fn identity_stream_file(
    ts_uid: &str,
    meta_instance: &str,
    study: &str,
    series: &str,
    instance: &str,
) -> Result<Vec<u8>, String> {
    let attributes = with_instance_identity(
        &video_attributes("YBR_PARTIAL_420", "60")?,
        study,
        series,
        instance,
    )?;
    identity_video_file(ts_uid, meta_instance, &attributes, &[&stream_bytes()])
}

/// The RS framing the composition requires, one part per named Content-Type
/// and payload, with the synthetic Content-Location per part.
fn rs_multipart_parts(parts: &[(&str, &[u8])]) -> Vec<u8> {
    let mut body = Vec::new();
    for (index, (content_type, payload)) in parts.iter().enumerate() {
        body.extend_from_slice(b"--");
        body.extend_from_slice(BOUNDARY.as_bytes());
        body.extend_from_slice(b"\r\nContent-Type: ");
        body.extend_from_slice(content_type.as_bytes());
        body.extend_from_slice(b"\r\nContent-Location: /synthetic/");
        body.extend_from_slice(index.to_string().as_bytes());
        body.extend_from_slice(b"\r\nContent-Length: ");
        body.extend_from_slice(payload.len().to_string().as_bytes());
        body.extend_from_slice(b"\r\n\r\n");
        body.extend_from_slice(payload);
        body.extend_from_slice(b"\r\n");
    }
    body.extend_from_slice(b"--");
    body.extend_from_slice(BOUNDARY.as_bytes());
    body.extend_from_slice(b"--");
    body
}

const BOUNDARY: &str = "f241-video-boundary";

/// Narrow the prepared outcome for assertions.
fn prepared_of(
    result: Result<PreparedVideoInstance, VideoComposeError>,
) -> Result<PreparedInstance, VideoComposeError> {
    result.map(|prepared| PreparedInstance {
        stream: prepared.stream().as_bytes().to_vec(),
        uid: prepared.transfer_syntax_uid().to_owned(),
        bits_stored: prepared.bits_stored(),
        declarations: prepared.declarations(),
    })
}

/// The URI composition prepares the actual stream and declarations of the
/// synthetic instance, and the same body through the RS framing with a plain
/// and a quoted matching transfer-syntax parameter prepares identically.
#[test]
fn uri_and_rs_compositions_prepare_the_actual_instance() -> TestResult {
    let file = identity_stream_file(H264_HIGH, INSTANCE_UID, STUDY_UID, SERIES_UID, INSTANCE_UID)?;
    let stream = stream_bytes();
    let want = PreparedInstance {
        stream: stream.clone(),
        uid: H264_HIGH.to_owned(),
        bits_stored: 8,
        declarations: VideoInstanceDeclarations {
            rows: 64,
            columns: 64,
            number_of_frames: 60,
            planar_configuration: Some(0),
            bits_allocated: 8,
            samples_per_pixel: 3,
        },
    };
    let uri = require(prepared_of(compose_video_instance(
        &file,
        &compose_request(VideoResponseRepresentation::WadoUri),
        &VIDEO_INSTANCE_LIMITS,
    )));
    assert_eq!(uri, want, "the URI composition prepares the instance");
    let plain = require(prepared_of(compose_video_instance(
        &rs_multipart_parts(&[("application/dicom", &file)]),
        &compose_request(VideoResponseRepresentation::WadoRs {
            boundary: BOUNDARY.to_owned(),
        }),
        &VIDEO_INSTANCE_LIMITS,
    )));
    assert_eq!(plain, want, "the plain RS composition prepares");
    let quoted = compose_video_instance(
        &rs_multipart_parts(&[(
            concat!(
                "application/dicom; transfer-syntax=\"",
                "1.2.840.10008.1.2.4.102\""
            ),
            &file,
        )]),
        &compose_request(VideoResponseRepresentation::WadoRs {
            boundary: BOUNDARY.to_owned(),
        }),
        &VIDEO_INSTANCE_LIMITS,
    );
    assert_eq!(
        require(prepared_of(quoted)),
        want,
        "the quoted matching parameter prepares"
    );
    Ok(())
}

/// The approved real payload: the existing 3701-byte identity MP4 composes
/// through the URI path byte-identically and demuxes to the clip's own
/// table, all sixty samples at 64 by 64. CPU demux only, no decoder or GPU
/// claim.
#[test]
fn the_identity_clip_composes_byte_identically_over_uri() -> TestResult {
    let identity =
        std::fs::read(IDENTITY_MP4).map_err(|error| format!("identity fixture: {error}"))?;
    assert_eq!(identity.len(), 3701, "the gold's own odd byte count");
    let mut padded = identity.clone();
    padded.push(0);
    let attributes = with_instance_identity(
        &video_attributes("YBR_PARTIAL_420", "60")?,
        STUDY_UID,
        SERIES_UID,
        INSTANCE_UID,
    )?;
    let mut data = attributes;
    data.extend(long_le((0x7FE0, 0x0003), *b"UV", &3701_u64.to_le_bytes())?);
    let file = identity_video_file(H264_HIGH, INSTANCE_UID, &data, &[&padded])?;
    let composed = require(prepared_of(compose_video_instance(
        &file,
        &compose_request(VideoResponseRepresentation::WadoUri),
        &VIDEO_INSTANCE_LIMITS,
    )));
    assert_eq!(composed.stream, identity, "the exact clip bytes");
    assert_eq!(
        composed.declarations,
        VideoInstanceDeclarations {
            rows: 64,
            columns: 64,
            number_of_frames: 60,
            planar_configuration: Some(0),
            bits_allocated: 8,
            samples_per_pixel: 3,
        }
    );
    let reference = demux(&identity, VideoCodec::H264)?;
    assert_eq!(
        demux(composed.stream.as_slice(), VideoCodec::H264)?,
        reference,
        "the composed stream demuxes to the clip's own table"
    );
    assert_eq!(reference.samples().len(), 60, "the gold's own frames");
    Ok(())
}

/// The framing and representation controls: zero and two RS parts, malformed
/// boundaries and MIME, a wrong part media type, MIME framing fed to the
/// Part 10 parser, and the caller's own encoded and decoded caps.
#[test]
fn composition_refuses_framing_media_type_and_limit_faults() -> TestResult {
    let file = identity_stream_file(H264_HIGH, INSTANCE_UID, STUDY_UID, SERIES_UID, INSTANCE_UID)?;
    let good = rs_multipart_parts(&[("application/dicom", &file)]);

    // Zero parts: an empty body is not multipart framing at all.
    assert_eq!(
        compose_video_instance(
            b"",
            &compose_request(VideoResponseRepresentation::WadoRs {
                boundary: BOUNDARY.to_owned(),
            }),
            &VIDEO_INSTANCE_LIMITS
        )
        .err(),
        Some(VideoComposeError::Framing(
            ocelli_dicom::SourceError::InvalidMultipart
        )),
        "an empty RS body refuses"
    );
    // Two parts under the production one-part cap: the parser's own
    // SizeLimit, no second instance is ever read. The same body parses as
    // two instances under the existing consumer with a loose cap, proving
    // the framing itself is valid and the refusal is the part-count rule.
    let two = rs_multipart_parts(&[("application/dicom", &file), ("application/dicom", &file)]);
    let two_kind = ocelli_dicom::SourceResponseKind::WadoRsInstances {
        boundary: BOUNDARY.to_owned(),
    };
    let two_loose_limits = SourceResponseLimits {
        max_parts: 2,
        ..VIDEO_INSTANCE_LIMITS
    };
    assert!(
        matches!(
            ocelli_dicom::DicomwebSource.consume_borrowed(&two, &two_kind, &two_loose_limits),
            Ok(ocelli_dicom::SourceBatch::Instances(instances)) if instances.len() == 2
        ),
        "the same two-part body is valid framing for the existing consumer"
    );
    assert_eq!(
        compose_video_instance(
            &two,
            &compose_request(VideoResponseRepresentation::WadoRs {
                boundary: BOUNDARY.to_owned(),
            }),
            &VIDEO_INSTANCE_LIMITS
        )
        .err(),
        Some(VideoComposeError::Framing(
            ocelli_dicom::SourceError::SizeLimit
        )),
        "a second RS part refuses under the one-part cap"
    );
    // Two parts under a loose caller cap: the composition's own
    // exactly-one rule, not a silent acceptance of the first.
    let loose = SourceResponseLimits {
        max_parts: 2,
        ..VIDEO_INSTANCE_LIMITS
    };
    assert_eq!(
        compose_video_instance(
            &two,
            &compose_request(VideoResponseRepresentation::WadoRs {
                boundary: BOUNDARY.to_owned(),
            }),
            &loose,
        )
        .err(),
        Some(VideoComposeError::Framing(
            ocelli_dicom::SourceError::InvalidMultipart
        )),
        "two parts refuse even under a loose caller cap"
    );
    // A malformed boundary is the parser's own boundary refusal.
    let bad_boundary = compose_video_instance(
        &good,
        &compose_request(VideoResponseRepresentation::WadoRs {
            boundary: "bad boundary ".to_owned(),
        }),
        &VIDEO_INSTANCE_LIMITS,
    )
    .err();
    assert_eq!(
        bad_boundary,
        Some(VideoComposeError::Framing(
            ocelli_dicom::SourceError::InvalidMultipartBoundary
        ))
    );
    // A malformed part header is the parser's own framing refusal.
    let malformed = b"--f241-video-boundary\r\nContent-Type application/dicom\r\nmore\r\n\r\nx\r\n--f241-video-boundary--".to_vec();
    assert_eq!(
        compose_video_instance(
            &malformed,
            &compose_request(VideoResponseRepresentation::WadoRs {
                boundary: BOUNDARY.to_owned(),
            }),
            &VIDEO_INSTANCE_LIMITS
        )
        .err(),
        Some(VideoComposeError::Framing(
            ocelli_dicom::SourceError::InvalidMultipart
        ))
    );
    // A wrong part media type refuses before any Part 10 work.
    assert_eq!(
        compose_video_instance(
            &rs_multipart_parts(&[("application/octet-stream", &file)]),
            &compose_request(VideoResponseRepresentation::WadoRs {
                boundary: BOUNDARY.to_owned(),
            }),
            &VIDEO_INSTANCE_LIMITS
        )
        .err(),
        Some(VideoComposeError::Framing(
            ocelli_dicom::SourceError::InvalidPartMediaType { part: 0 }
        ))
    );
    // MIME framing fed to the Part 10 parser is a named parse refusal, not
    // a fallback or a guessed projection.
    assert_eq!(
        compose_video_instance(
            &good,
            &compose_request(VideoResponseRepresentation::WadoUri),
            &VIDEO_INSTANCE_LIMITS
        )
        .err(),
        Some(VideoComposeError::Parse(
            ocelli_dicom::ParseError::MissingDicmPrefix
        )),
        "MIME framing is not silently read as Part 10"
    );
    // The caller's own encoded cap bounds the body before any parse, and
    // the caller's own decoded cap bounds the data set inside it.
    let tight_encoded = SourceResponseLimits {
        encoded_body_max: 16,
        ..VIDEO_INSTANCE_LIMITS
    };
    assert_eq!(
        compose_video_instance(
            &file,
            &compose_request(VideoResponseRepresentation::WadoUri),
            &tight_encoded,
        )
        .err(),
        Some(VideoComposeError::Framing(
            ocelli_dicom::SourceError::SizeLimit
        ))
    );
    let tight_decoded = SourceResponseLimits {
        decoded_max: 16,
        ..VIDEO_INSTANCE_LIMITS
    };
    assert_eq!(
        compose_video_instance(
            &file,
            &compose_request(VideoResponseRepresentation::WadoUri),
            &tight_decoded,
        )
        .err(),
        Some(VideoComposeError::Parse(
            ocelli_dicom::ParseError::SizeLimit
        ))
    );
    // A truncated body is the parser's own named class, never a panic.
    assert_eq!(
        compose_video_instance(
            file.get(..100).ok_or("truncated")?,
            &compose_request(VideoResponseRepresentation::WadoUri),
            &VIDEO_INSTANCE_LIMITS
        )
        .err(),
        Some(VideoComposeError::Parse(
            ocelli_dicom::ParseError::TruncatedPart10
        ))
    );
    // The approved production caps, as the constant itself records them.
    assert_eq!(
        VIDEO_INSTANCE_LIMITS,
        SourceResponseLimits {
            encoded_body_max: 33_554_432,
            decoded_max: 67_108_864,
            max_parts: 1,
            max_rows: 0,
        }
    );
    Ok(())
}

/// The identity controls: wrong UID VR, wrong VM, invalid parsed syntax,
/// wrong values, a malformed requested triple, the File Meta contradiction,
/// and a quoted part transfer-syntax that disagrees with File Meta.
#[test]
fn composition_refuses_identity_faults_by_name() -> TestResult {
    // Wrong VR on SeriesInstanceUID, the identity element rebuilt as LO.
    let lo_series = with_short_element(
        &with_instance_identity(
            &video_attributes("YBR_PARTIAL_420", "60")?,
            STUDY_UID,
            SERIES_UID,
            INSTANCE_UID,
        )?,
        (0x0020, 0x000E),
        *b"LO",
        &ui(SERIES_UID)?,
    )?;
    let lo_file = identity_video_file(H264_HIGH, INSTANCE_UID, &lo_series, &[&stream_bytes()])?;
    assert_eq!(
        compose_video_instance(
            &lo_file,
            &compose_request(VideoResponseRepresentation::WadoUri),
            &VIDEO_INSTANCE_LIMITS
        )
        .err(),
        Some(VideoComposeError::Identity(
            ExpectedIdentityError::InvalidValue
        )),
        "a wrong identity VR refuses"
    );
    // Wrong VM on StudyInstanceUID: two backslash-delimited values.
    let vm2_study = with_short_element(
        &with_instance_identity(
            &video_attributes("YBR_PARTIAL_420", "60")?,
            STUDY_UID,
            SERIES_UID,
            INSTANCE_UID,
        )?,
        (0x0020, 0x000D),
        *b"UI",
        &ui("2.25.101\\2.25.199")?,
    )?;
    let vm2_file = identity_video_file(H264_HIGH, INSTANCE_UID, &vm2_study, &[&stream_bytes()])?;
    assert_eq!(
        compose_video_instance(
            &vm2_file,
            &compose_request(VideoResponseRepresentation::WadoUri),
            &VIDEO_INSTANCE_LIMITS
        )
        .err(),
        Some(VideoComposeError::Identity(
            ExpectedIdentityError::InvalidValue
        )),
        "a two-valued identity refuses"
    );
    // Invalid parsed UID syntax: a leading zero component.
    let zero_study = with_short_element(
        &with_instance_identity(
            &video_attributes("YBR_PARTIAL_420", "60")?,
            STUDY_UID,
            SERIES_UID,
            INSTANCE_UID,
        )?,
        (0x0020, 0x000D),
        *b"UI",
        &ui("2.25.0101")?,
    )?;
    let zero_file = identity_video_file(H264_HIGH, INSTANCE_UID, &zero_study, &[&stream_bytes()])?;
    assert_eq!(
        compose_video_instance(
            &zero_file,
            &compose_request(VideoResponseRepresentation::WadoUri),
            &VIDEO_INSTANCE_LIMITS
        )
        .err(),
        Some(VideoComposeError::Identity(
            ExpectedIdentityError::InvalidValue
        )),
        "invalid parsed UID syntax refuses"
    );
    // A wrong SOP Instance value against the correct request.
    let wrong_instance =
        identity_stream_file(H264_HIGH, "2.25.999", STUDY_UID, SERIES_UID, "2.25.999")?;
    assert_eq!(
        compose_video_instance(
            &wrong_instance,
            &compose_request(VideoResponseRepresentation::WadoUri),
            &VIDEO_INSTANCE_LIMITS
        )
        .err(),
        Some(VideoComposeError::Identity(
            ExpectedIdentityError::InvalidValue
        )),
        "a wrong instance value refuses"
    );
    // A malformed requested triple refuses before any body work, even
    // though the struct's fields are public.
    let malformed_request = VideoInstanceRequest {
        representation: VideoResponseRepresentation::WadoUri,
        expected: ExpectedInstanceIdentity {
            study_uid: "2.25.0101".to_owned(),
            series_uid: SERIES_UID.to_owned(),
            instance_uid: INSTANCE_UID.to_owned(),
        },
    };
    assert_eq!(
        compose_video_instance(b"", &malformed_request, &VIDEO_INSTANCE_LIMITS).err(),
        Some(VideoComposeError::InvalidRequest)
    );
    // A File Meta SOP Instance UID that contradicts the data set and the
    // request refuses even though every parsed identity element matches.
    let meta_mismatch =
        identity_stream_file(H264_HIGH, "2.25.1", STUDY_UID, SERIES_UID, INSTANCE_UID)?;
    assert_eq!(
        compose_video_instance(
            &meta_mismatch,
            &compose_request(VideoResponseRepresentation::WadoUri),
            &VIDEO_INSTANCE_LIMITS
        )
        .err(),
        Some(VideoComposeError::FileMetaContradiction),
        "a contradicting File Meta instance UID refuses"
    );
    // A quoted part transfer-syntax that disagrees with File Meta refuses,
    // and is never used to override the body's own syntax.
    let file = identity_stream_file(H264_HIGH, INSTANCE_UID, STUDY_UID, SERIES_UID, INSTANCE_UID)?;
    assert_eq!(
        compose_video_instance(
            &rs_multipart_parts(&[(
                concat!(
                    "application/dicom; transfer-syntax=\"",
                    "1.2.840.10008.1.2.1\""
                ),
                &file,
            )]),
            &compose_request(VideoResponseRepresentation::WadoRs {
                boundary: BOUNDARY.to_owned(),
            }),
            &VIDEO_INSTANCE_LIMITS,
        )
        .err(),
        Some(VideoComposeError::TransferSyntaxDisagreement),
        "a disagreeing part transfer-syntax parameter refuses"
    );
    Ok(())
}

/// A genuine native still keeps the NotVideo refusal through composition,
/// and MONOCHROME2 on a non-MPEG-2 video syntax keeps the existing
/// video-only photometric gate's refusal, PS3.5 8.2.5 to 8.2.11 naming
/// single-component MONOCHROME2 on the MPEG2 syntaxes only, both separate
/// from the malformed and identity classes.
#[test]
fn composition_preserves_the_native_preparation_refusals() -> TestResult {
    // A conformant 64 by 64 one-frame RGB still: the shared 64 by 64
    // attributes with Photometric RGB and one frame, the identity triple,
    // and native 8-bit three-sample Pixel Data of exactly 64x64x3 bytes.
    // Explicit VR Little Endian selects the image route and the Meta SOP
    // Instance UID matches the data set and the request, so the only fault
    // is the still transfer syntax itself.
    let still_attributes = with_instance_identity(
        &video_attributes("RGB", "1")?,
        STUDY_UID,
        SERIES_UID,
        INSTANCE_UID,
    )?;
    let mut still_data = still_attributes;
    still_data.extend(native_pixel_data()?);
    let still = part10_with_ts(INSTANCE_UID, EXPLICIT_VR_LE, &still_data)?;

    // Independent consumer proof, not the composer's own reading: the
    // existing open_frame opens this object as a real still image and its
    // chain maps a stored value through, so the fixture is a valid native
    // still, not merely an unusable payload. PS3.3 C.7.6.3.1's RGB, three
    // interleaved samples.
    let parsed_still = parse_part10(&still).map_err(|error| format!("PARSE {error}"))?;
    let opened = require(open_frame(&parsed_still, 0));
    assert_eq!(opened.photometric(), PhotometricInterpretation::Rgb);
    assert!(matches!(opened.colour(), ColourSelection::Colour { .. }));
    let modality = opened.modality().apply(Stored(0.0));
    assert_eq!(
        modality.0.to_bits(),
        0.0_f32.to_bits(),
        "an absent rescale maps stored to itself"
    );
    // The same object through the composer: the still syntax is refused by
    // the native gate, never silently installed.
    assert_eq!(
        compose_video_instance(
            &still,
            &compose_request(VideoResponseRepresentation::WadoUri),
            &VIDEO_INSTANCE_LIMITS
        )
        .err(),
        Some(VideoComposeError::Prepare(
            PreparedVideoError::NotVideoTransferSyntax
        )),
        "a genuine native still keeps its NotVideo refusal"
    );
    // Still-syntax classification control: an encapsulated twelve-byte
    // synthetic stream under JPEG Baseline with the same identity also
    // refuses by syntax. Its payload is not a valid JPEG codestream, so
    // this asserts classification only, never a valid still.
    let jpeg_classification = identity_stream_file(
        JPEG_BASELINE,
        INSTANCE_UID,
        STUDY_UID,
        SERIES_UID,
        INSTANCE_UID,
    )?;
    assert_eq!(
        compose_video_instance(
            &jpeg_classification,
            &compose_request(VideoResponseRepresentation::WadoUri),
            &VIDEO_INSTANCE_LIMITS
        )
        .err(),
        Some(VideoComposeError::Prepare(
            PreparedVideoError::NotVideoTransferSyntax
        )),
        "a JPEG Baseline object is classified as a still by syntax alone"
    );
    // The one intended fault is the photometric text: the object is
    // otherwise the conformant identity video file, so the refusal names
    // the preserved colour gate and nothing else.
    let monochrome_attributes = with_short_element(
        &with_instance_identity(
            &video_attributes("MONOCHROME2", "60")?,
            STUDY_UID,
            SERIES_UID,
            INSTANCE_UID,
        )?,
        (0x0008, 0x0016),
        *b"UI",
        &ui("1.2.840.10008.5.1.4.1.1.7")?,
    )?;
    let monochrome_file = identity_video_file(
        H264_HIGH,
        INSTANCE_UID,
        &monochrome_attributes,
        &[&stream_bytes()],
    )?;
    assert_eq!(
        compose_video_instance(
            &monochrome_file,
            &compose_request(VideoResponseRepresentation::WadoUri),
            &VIDEO_INSTANCE_LIMITS
        )
        .err(),
        Some(VideoComposeError::Prepare(PreparedVideoError::Photometric)),
        "MONOCHROME2 on a non-MPEG-2 video syntax keeps the photometric gate's refusal"
    );
    Ok(())
}
