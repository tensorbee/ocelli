//! Sample tables of the video demuxer, AC3, AC4 and the demux half of AC5 of
//! the F-241 plan, with the codec configuration and the refusals by name.
//!
//! No expected value here comes from running `demux`. Each one comes from one
//! of two places. The first is an independent reader written in this file
//! from the published container text: the MP4 sample table boxes as Apple's
//! QuickTime File Format documents them, and the transport stream packet, PSI
//! and PES syntax of Rec. ITU-T H.222.0 (08/2023). The second is the
//! construction of the clip in `fixtures/video/generate_video.py`, which names
//! the ffmpeg arguments that fixed the value, a group of 12 or a BT.709 matrix.
//!
//! The readers are deliberately simpler than the demuxer. They materialise one
//! row per sample from the boxes, and they compare elementary streams by the
//! bytes of their coded pictures, so a sample from MP4 and the same sample from
//! a transport stream are matched by content rather than by position.

use std::{error::Error, num::NonZeroU32, ops::Range, path::Path};

use ocelli_codec::video::{
    ColourDescription, ColourSource, FrameSize, Sample, SampleFormat, SampleTable, VideoCodec,
    VideoContainer, VideoError, demux, sample_head,
};

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

fn fixture(name: &str) -> TestResult<Vec<u8>> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/video")
        .join(name);
    Ok(std::fs::read(path)?)
}

fn bytes_at(bytes: &[u8], offset: usize, length: usize) -> TestResult<&[u8]> {
    let end = offset.checked_add(length).ok_or("offset overflow")?;
    bytes
        .get(offset..end)
        .ok_or_else(|| format!("{length} bytes at {offset} are out of range").into())
}

fn be16(bytes: &[u8], offset: usize) -> TestResult<u16> {
    let field = bytes_at(bytes, offset, 2)?;
    Ok(u16::from_be_bytes(field.try_into()?))
}

fn be32(bytes: &[u8], offset: usize) -> TestResult<u32> {
    let field = bytes_at(bytes, offset, 4)?;
    Ok(u32::from_be_bytes(field.try_into()?))
}

fn be64(bytes: &[u8], offset: usize) -> TestResult<u64> {
    let field = bytes_at(bytes, offset, 8)?;
    Ok(u64::from_be_bytes(field.try_into()?))
}

fn byte(bytes: &[u8], offset: usize) -> TestResult<u8> {
    bytes
        .get(offset)
        .copied()
        .ok_or_else(|| format!("byte {offset} is out of range").into())
}

fn index(value: u32) -> TestResult<usize> {
    Ok(usize::try_from(value)?)
}

// ---------------------------------------------------------------------------
// Independent MP4 reader. Box layout from Apple's QuickTime File Format,
// "Atoms": a 32-bit size counting the header, a four character type, a size
// of 1 meaning a 64-bit size follows the type, and a size of 0 meaning the box
// runs to the end of its parent. Sample table layouts from the same document's
// pages for stts, ctts, stss, stsc, stsz, stco and co64.
// ---------------------------------------------------------------------------

/// One box, its type and the byte range of its body.
#[derive(Clone, Copy, Debug)]
struct Mp4Box {
    kind: [u8; 4],
    body: usize,
    end: usize,
}

fn boxes(bytes: &[u8], start: usize, end: usize) -> TestResult<Vec<Mp4Box>> {
    let mut found = Vec::new();
    let mut position = start;
    while position < end {
        let size32 = be32(bytes, position)?;
        let kind: [u8; 4] = bytes_at(bytes, position + 4, 4)?.try_into()?;
        let (header, size) = match size32 {
            0 => (8, end - position),
            1 => (16, usize::try_from(be64(bytes, position + 8)?)?),
            other => (8, index(other)?),
        };
        let box_end = position.checked_add(size).ok_or("box size overflow")?;
        if size < header || box_end > end {
            return Err(format!("box {kind:?} at {position} overruns its parent").into());
        }
        found.push(Mp4Box {
            kind,
            body: position + header,
            end: box_end,
        });
        position = box_end;
    }
    Ok(found)
}

fn child(bytes: &[u8], parent: Mp4Box, kind: &[u8; 4]) -> TestResult<Option<Mp4Box>> {
    Ok(boxes(bytes, parent.body, parent.end)?
        .into_iter()
        .find(|candidate| &candidate.kind == kind))
}

fn require(bytes: &[u8], parent: Mp4Box, kind: &[u8; 4]) -> TestResult<Mp4Box> {
    child(bytes, parent, kind)?.ok_or_else(|| format!("no {kind:?} box").into())
}

/// One sample of the reference table, in decode order.
#[derive(Clone, Copy, Debug)]
struct ReferenceSample {
    offset: usize,
    size: usize,
    composition_time: i64,
    sync: bool,
}

struct ReferenceTrack {
    timescale: u32,
    entry: [u8; 4],
    /// The body of the sample entry's configuration box, avcC or hvcC.
    configuration: Option<Vec<u8>>,
    samples: Vec<ReferenceSample>,
}

/// The first track whose handler is `vide`, read box by box.
fn reference_mp4(bytes: &[u8]) -> TestResult<ReferenceTrack> {
    let top = boxes(bytes, 0, bytes.len())?;
    let moov = top
        .into_iter()
        .find(|candidate| &candidate.kind == b"moov")
        .ok_or("no moov box")?;
    for trak in boxes(bytes, moov.body, moov.end)? {
        if &trak.kind != b"trak" {
            continue;
        }
        let mdia = require(bytes, trak, b"mdia")?;
        let hdlr = require(bytes, mdia, b"hdlr")?;
        // Version and flags, then a 32-bit pre_defined or component type,
        // then the 32-bit handler type.
        if bytes_at(bytes, hdlr.body + 8, 4)? != b"vide" {
            continue;
        }
        let mdhd = require(bytes, mdia, b"mdhd")?;
        // Version 0 has two 32-bit times before the time scale, version 1 two
        // 64-bit times.
        let timescale = match byte(bytes, mdhd.body)? {
            0 => be32(bytes, mdhd.body + 12)?,
            _ => be32(bytes, mdhd.body + 20)?,
        };
        let stbl = require(bytes, require(bytes, mdia, b"minf")?, b"stbl")?;
        let (entry, configuration) = sample_entry(bytes, require(bytes, stbl, b"stsd")?)?;
        let samples = reference_samples(bytes, stbl)?;
        return Ok(ReferenceTrack {
            timescale,
            entry,
            configuration,
            samples,
        });
    }
    Err("no video track".into())
}

fn sample_entry(bytes: &[u8], stsd: Mp4Box) -> TestResult<([u8; 4], Option<Vec<u8>>)> {
    // Version, flags and a 32-bit entry count precede the entries.
    let entries = boxes(bytes, stsd.body + 8, stsd.end)?;
    let entry = entries.first().ok_or("empty stsd")?;
    // A visual sample entry has 78 bytes of fixed fields: six reserved bytes
    // and a data reference index, then 70 bytes of image description.
    let children = boxes(bytes, entry.body + 78, entry.end)?;
    let configuration = children
        .iter()
        .find(|candidate| &candidate.kind == b"avcC" || &candidate.kind == b"hvcC")
        .map(|found| bytes_at(bytes, found.body, found.end - found.body).map(<[u8]>::to_vec))
        .transpose()?;
    Ok((entry.kind, configuration))
}

fn entry_count(bytes: &[u8], table: Mp4Box) -> TestResult<usize> {
    index(be32(bytes, table.body + 4)?)
}

fn reference_samples(bytes: &[u8], stbl: Mp4Box) -> TestResult<Vec<ReferenceSample>> {
    // stts: runs of (sample count, sample delta), decode times summed.
    let stts = require(bytes, stbl, b"stts")?;
    let mut decode_times = Vec::new();
    let mut time = 0i64;
    for run in 0..entry_count(bytes, stts)? {
        let at = stts.body + 8 + run * 8;
        for _ in 0..be32(bytes, at)? {
            decode_times.push(time);
            time += i64::from(be32(bytes, at + 4)?);
        }
    }
    // ctts: runs of (sample count, offset), unsigned in version 0 and signed
    // in version 1. Absent means presentation follows decode order.
    let mut offsets = vec![0i64; decode_times.len()];
    if let Some(ctts) = child(bytes, stbl, b"ctts")? {
        let signed = byte(bytes, ctts.body)? == 1;
        let mut sample = 0usize;
        for run in 0..entry_count(bytes, ctts)? {
            let at = ctts.body + 8 + run * 8;
            let raw = be32(bytes, at + 4)?;
            let offset = if signed {
                i64::from(i32::from_be_bytes(raw.to_be_bytes()))
            } else {
                i64::from(raw)
            };
            for _ in 0..be32(bytes, at)? {
                *offsets
                    .get_mut(sample)
                    .ok_or("ctts covers too many samples")? = offset;
                sample += 1;
            }
        }
    }
    // stss: one-based sample numbers. Absent means every sample is a sync
    // sample.
    let mut sync = vec![true; decode_times.len()];
    if let Some(stss) = child(bytes, stbl, b"stss")? {
        sync.fill(false);
        for entry in 0..entry_count(bytes, stss)? {
            let number = index(be32(bytes, stss.body + 8 + entry * 4)?)?;
            let zero_based = number.checked_sub(1).ok_or("stss number 0")?;
            *sync.get_mut(zero_based).ok_or("stss number out of range")? = true;
        }
    }
    // stsz: a constant size, or zero followed by one size per sample.
    let stsz = require(bytes, stbl, b"stsz")?;
    let constant = index(be32(bytes, stsz.body + 4)?)?;
    let count = index(be32(bytes, stsz.body + 8)?)?;
    let mut sizes = Vec::with_capacity(count);
    for sample in 0..count {
        sizes.push(if constant == 0 {
            index(be32(bytes, stsz.body + 12 + sample * 4)?)?
        } else {
            constant
        });
    }
    // stco or co64: one file offset per chunk.
    let mut chunks = Vec::new();
    if let Some(stco) = child(bytes, stbl, b"stco")? {
        for chunk in 0..entry_count(bytes, stco)? {
            chunks.push(index(be32(bytes, stco.body + 8 + chunk * 4)?)?);
        }
    } else {
        let co64 = require(bytes, stbl, b"co64")?;
        for chunk in 0..entry_count(bytes, co64)? {
            chunks.push(usize::try_from(be64(bytes, co64.body + 8 + chunk * 8)?)?);
        }
    }
    // stsc: runs of (first chunk, samples per chunk, description index),
    // with one-based chunk numbers. Every chunk is expanded on its own.
    let stsc = require(bytes, stbl, b"stsc")?;
    let runs = entry_count(bytes, stsc)?;
    let mut per_chunk = vec![0usize; chunks.len()];
    for run in 0..runs {
        let at = stsc.body + 8 + run * 12;
        let first = index(be32(bytes, at)?)?;
        let next = if run + 1 < runs {
            index(be32(bytes, at + 12)?)?
        } else {
            chunks.len() + 1
        };
        for chunk in first..next {
            *per_chunk
                .get_mut(chunk.checked_sub(1).ok_or("chunk 0")?)
                .ok_or("stsc chunk out of range")? = index(be32(bytes, at + 4)?)?;
        }
    }
    let mut samples = Vec::with_capacity(count);
    for (chunk, start) in chunks.iter().enumerate() {
        let mut offset = *start;
        for _ in 0..*per_chunk.get(chunk).ok_or("chunk out of range")? {
            let decode_index = samples.len();
            let size = *sizes
                .get(decode_index)
                .ok_or("stsc covers too many samples")?;
            samples.push(ReferenceSample {
                offset,
                size,
                composition_time: decode_times.get(decode_index).ok_or("stts too short")?
                    + offsets.get(decode_index).ok_or("ctts too short")?,
                sync: *sync.get(decode_index).ok_or("stss too short")?,
            });
            offset += size;
        }
    }
    if samples.len() != count || decode_times.len() != count {
        return Err("stts, stsz and stsc disagree on the sample count".into());
    }
    Ok(samples)
}

/// The reference samples in presentation order, each with its decode index.
fn presentation(track: &ReferenceTrack) -> Vec<(usize, ReferenceSample)> {
    let mut ordered: Vec<(usize, ReferenceSample)> =
        track.samples.iter().copied().enumerate().collect();
    ordered.sort_by_key(|(_, sample)| sample.composition_time);
    ordered
}

// ---------------------------------------------------------------------------
// Coded picture identity. A sample's identity is the list of its coded slice
// NAL units, without start codes or length fields and without the access unit
// delimiters and parameter sets a muxer may add. Rec. ITU-T H.264 (08/2024)
// Table 7-1 gives nal_unit_type 1 to 5 as coded slices in the low five bits of
// the first byte, and Rec. ITU-T H.265 (07/2024) Table 7-1 gives 0 to 31 as
// VCL types in bits 1 to 6. For MPEG-2 the identity is the bytes from the
// first slice start code of the picture, Rec. ITU-T H.262 (02/2000) Table 6-1.
// ---------------------------------------------------------------------------

fn is_vcl(codec: VideoCodec, header: u8) -> bool {
    match codec {
        VideoCodec::H264 => (1..=5).contains(&(header & 0x1F)),
        VideoCodec::H265 => (header >> 1) & 0x3F <= 31,
        VideoCodec::Mpeg2 => false,
    }
}

fn length_prefixed_slices(
    data: &[u8],
    length_size: usize,
    codec: VideoCodec,
) -> TestResult<Vec<Vec<u8>>> {
    let mut slices = Vec::new();
    let mut position = 0usize;
    while position < data.len() {
        let mut length = 0usize;
        for byte_index in 0..length_size {
            length = length << 8 | usize::from(byte(data, position + byte_index)?);
        }
        let nal = bytes_at(data, position + length_size, length)?;
        if is_vcl(codec, byte(nal, 0)?) {
            slices.push(nal.to_vec());
        }
        position += length_size + length;
    }
    Ok(slices)
}

/// NAL units of a start code stream. A unit runs to the next 0x000001 and
/// loses the zero bytes before it, which belong to the next start code.
fn start_code_units(data: &[u8]) -> Vec<&[u8]> {
    let mut starts = Vec::new();
    let mut position = 0usize;
    while let Some(found) = data
        .get(position..)
        .and_then(|rest| rest.windows(3).position(|window| window == [0, 0, 1]))
    {
        starts.push(position + found + 3);
        position += found + 3;
    }
    let mut units = Vec::new();
    for (number, start) in starts.iter().enumerate() {
        let mut end = starts.get(number + 1).map_or(data.len(), |next| next - 3);
        while end > *start && data.get(end - 1) == Some(&0) {
            end -= 1;
        }
        if let Some(unit) = data.get(*start..end) {
            units.push(unit);
        }
    }
    units
}

fn start_code_slices(data: &[u8], codec: VideoCodec) -> Vec<Vec<u8>> {
    start_code_units(data)
        .into_iter()
        .filter(|unit| unit.first().is_some_and(|header| is_vcl(codec, *header)))
        .map(<[u8]>::to_vec)
        .collect()
}

fn mpeg2_picture(data: &[u8]) -> TestResult<Vec<u8>> {
    // The first slice_start_code, 01 to AF in Table 6-1, after the picture
    // header. Starting at the slices leaves temporal_reference out, which
    // `mpeg2_tr_wrap.m2v` renumbers.
    let picture = data
        .windows(4)
        .position(|window| window == [0, 0, 1, 0])
        .ok_or("no picture start code")?;
    let start = picture
        + data
            .get(picture..)
            .ok_or("picture out of range")?
            .windows(4)
            .position(|window| matches!(window, [0, 0, 1, 0x01..=0xAF]))
            .ok_or("no slice start code")?;
    let mut end = data.len();
    while end > start && data.get(end - 1) == Some(&0) {
        end -= 1;
    }
    Ok(bytes_at(data, start, end - start)?.to_vec())
}

fn identity(data: &[u8], format: SampleFormat, codec: VideoCodec) -> TestResult<Vec<Vec<u8>>> {
    if codec == VideoCodec::Mpeg2 {
        return Ok(vec![mpeg2_picture(data)?]);
    }
    match format {
        SampleFormat::LengthPrefixed { length_size } => {
            length_prefixed_slices(data, usize::from(length_size), codec)
        }
        SampleFormat::StartCodes => Ok(start_code_slices(data, codec)),
    }
}

fn sample_bytes<'a>(
    table: &'a SampleTable,
    input: &'a [u8],
    sample: &Sample,
) -> TestResult<&'a [u8]> {
    table
        .sample_data(input, sample)
        .ok_or_else(|| "sample range outside its buffer".into())
}

/// The length field size of an avcC or hvcC record. Both keep
/// lengthSizeMinusOne in the low two bits of a fixed byte, 4 in an
/// AVCDecoderConfigurationRecord and 21 in an HEVCDecoderConfigurationRecord,
/// ISO/IEC 14496-15 5.3.3.1 and 8.3.3.1. Those clauses were not available to
/// read, so the offsets are a shared transcription a reviewer checks.
fn reference_length_size(track: &ReferenceTrack) -> TestResult<SampleFormat> {
    let Some(record) = &track.configuration else {
        return Ok(SampleFormat::StartCodes);
    };
    let at = if &track.entry == b"hvc1" || &track.entry == b"hev1" {
        21
    } else {
        4
    };
    Ok(SampleFormat::LengthPrefixed {
        length_size: (byte(record, at)? & 0x03) + 1,
    })
}

/// The NAL units of one length-prefixed MP4 sample, in order, decoded from
/// the reference reader's own offsets, so a fixture's parameter set
/// availability is checked independently of the demuxer.
fn sample_nal_units(
    input: &[u8],
    track: &ReferenceTrack,
    decode_index: usize,
) -> TestResult<Vec<Vec<u8>>> {
    let sample = track
        .samples
        .get(decode_index)
        .ok_or("no such decode index")?;
    let SampleFormat::LengthPrefixed { length_size } = reference_length_size(track)? else {
        return Err("the delta fixtures are length prefixed".into());
    };
    let data = bytes_at(input, sample.offset, sample.size)?;
    let width = usize::from(length_size);
    let mut units = Vec::new();
    let mut position = 0usize;
    while position < data.len() {
        let mut length = 0usize;
        for step in 0..width {
            length = length << 8 | usize::from(byte(data, position + step)?);
        }
        units.push(bytes_at(data, position + width, length)?.to_vec());
        position += width + length;
    }
    Ok(units)
}

/// The nal_unit_type of one NAL unit: the low five bits of the first byte
/// for H.264 and bits one to six for HEVC, Rec. ITU-T H.264 (08/2024)
/// Table 7-1 and H.265 (07/2024) Table 7-1.
fn nal_kind(track: &ReferenceTrack, nal: &[u8]) -> TestResult<u8> {
    Ok(if &track.entry == b"hvc1" || &track.entry == b"hev1" {
        (byte(nal, 0)? >> 1) & 0x3F
    } else {
        byte(nal, 0)? & 0x1F
    })
}

// ---------------------------------------------------------------------------
// Comparisons
// ---------------------------------------------------------------------------

/// AC3's rule: every sample of the table is the reference sample at the same
/// presentation position, with its byte range, its composition time, its
/// decode index and its sync flag read from the boxes.
fn assert_matches_boxes(
    input: &[u8],
    codec: VideoCodec,
) -> TestResult<(SampleTable, ReferenceTrack)> {
    let track = reference_mp4(input)?;
    let table = demux(input, codec)?;
    assert_eq!(table.container(), VideoContainer::Mp4);
    assert_eq!(table.timescale(), NonZeroU32::new(track.timescale));
    let expected = presentation(&track);
    assert_eq!(table.samples().len(), expected.len());
    for (position, (sample, (decode_index, reference))) in
        table.samples().iter().zip(&expected).enumerate()
    {
        assert_eq!(
            sample.range,
            reference.offset..reference.offset + reference.size,
            "byte range of presentation sample {position}"
        );
        assert_eq!(sample.pts, reference.composition_time, "pts of {position}");
        assert_eq!(
            sample.decode_index, *decode_index,
            "decode index of {position}"
        );
        assert_eq!(
            sample.random_access, reference.sync,
            "sync flag of {position}"
        );
    }
    Ok((table, track))
}

/// AC4's rule: a table from another container holds the same coded pictures
/// in the same presentation order, with the same decode order and random
/// access points, and presentation times that differ from the MP4 ones only by
/// a constant and the time scale. A bare elementary stream has no times, so
/// its pts counts frames.
fn assert_same_table(
    reference_input: &[u8],
    other_input: &[u8],
    codec: VideoCodec,
    container: VideoContainer,
) -> TestResult<SampleTable> {
    let track = reference_mp4(reference_input)?;
    let reference_format = reference_length_size(&track)?;
    let expected = presentation(&track);
    let table = demux(other_input, codec)?;
    assert_eq!(table.container(), container);
    assert_eq!(table.samples().len(), expected.len());
    let first_reference = expected
        .first()
        .ok_or("empty reference")?
        .1
        .composition_time;
    let first = table.samples().first().ok_or("empty table")?.pts;
    for (position, (sample, (decode_index, reference))) in
        table.samples().iter().zip(&expected).enumerate()
    {
        let reference_data = bytes_at(reference_input, reference.offset, reference.size)?;
        assert_eq!(
            identity(
                sample_bytes(&table, other_input, sample)?,
                table.codec_config().sample_format,
                codec
            )?,
            identity(reference_data, reference_format, codec)?,
            "coded picture at presentation position {position}"
        );
        assert_eq!(
            sample.decode_index, *decode_index,
            "decode index of {position}"
        );
        assert_eq!(
            sample.random_access, reference.sync,
            "random access of {position}"
        );
        match table.timescale() {
            Some(timescale) => {
                // Cross-multiplied, so no division rounds.
                let here = i128::from(sample.pts - first) * i128::from(track.timescale);
                let there = i128::from(reference.composition_time - first_reference)
                    * i128::from(timescale.get());
                assert_eq!(here, there, "presentation time of {position}");
            }
            None => assert_eq!(
                sample.pts,
                i64::try_from(position)?,
                "frame count of {position}"
            ),
        }
    }
    assert_access_unit_structure(&table, other_input, codec)?;
    Ok(table)
}

/// A start code stream's samples, taken in decode order, cover its bytes
/// with no gap and no overlap, and each is one access unit as Rec. ITU-T H.264
/// (08/2024) 7.4.1.2.3 and Rec. ITU-T H.265 (07/2024) 7.4.2.4.4 order one: no
/// access unit delimiter, parameter set or prefix SEI follows the last coded
/// slice of the picture, because each of those starts the next access unit.
fn assert_access_unit_structure(
    table: &SampleTable,
    input: &[u8],
    codec: VideoCodec,
) -> TestResult {
    if table.codec_config().sample_format != SampleFormat::StartCodes {
        return Ok(());
    }
    let mut by_decode: Vec<&Sample> = table.samples().iter().collect();
    by_decode.sort_by_key(|sample| sample.decode_index);
    for pair in by_decode.windows(2) {
        if let [earlier, later] = pair {
            assert_eq!(
                earlier.range.end, later.range.start,
                "samples abut in decode order"
            );
        }
    }
    if codec == VideoCodec::Mpeg2 {
        return Ok(());
    }
    for sample in by_decode {
        let data = sample_bytes(table, input, sample)?;
        let mut seen_slice = false;
        for unit in start_code_units(data) {
            let header = byte(unit, 0)?;
            let opens_unit = match codec {
                // Table 7-1: 6 SEI, 7 SPS, 8 PPS, 9 access unit delimiter and
                // 14 to 18.
                VideoCodec::H264 => matches!(header & 0x1F, 6..=9 | 14..=18),
                // Table 7-1: 32 to 35 VPS, SPS, PPS and access unit delimiter,
                // 39 prefix SEI, 41 to 44 and 48 to 55, for nuh_layer_id 0.
                _ => {
                    let kind = (header >> 1) & 0x3F;
                    let layer_zero = header & 0x01 == 0 && byte(unit, 1)? >> 3 == 0;
                    layer_zero && matches!(kind, 32..=35 | 39 | 41..=44 | 48..=55)
                }
            };
            assert!(
                !(seen_slice && opens_unit),
                "a unit that opens an access unit follows a slice"
            );
            seen_slice |= is_vcl(codec, header);
        }
        assert!(seen_slice, "every access unit holds a coded picture");
    }
    Ok(())
}

fn presentation_raps(table: &SampleTable) -> Vec<usize> {
    table
        .samples()
        .iter()
        .enumerate()
        .filter(|(_, sample)| sample.random_access)
        .map(|(position, _)| position)
        .collect()
}

// ---------------------------------------------------------------------------
// AC3, MP4
// ---------------------------------------------------------------------------

/// AC3. 60 frames from `-frames:v 60`, a group of 12 from `keyint=12` with
/// `min-keyint=12` and `scenecut=0`, so the IDR pictures are frames 0, 12, 24,
/// 36 and 48 in both orders, and two B-frames from `bframes=2`, so the
/// presentation order is not the decode order.
#[test]
fn ac3_mp4_h264_table_follows_its_boxes() -> TestResult {
    let input = fixture("h264_gop12.mp4")?;
    let (table, track) = assert_matches_boxes(&input, VideoCodec::H264)?;
    assert_eq!(table.samples().len(), 60);
    assert_eq!(presentation_raps(&table), [0, 12, 24, 36, 48]);
    let decode_raps: Vec<usize> = track
        .samples
        .iter()
        .enumerate()
        .filter(|(_, sample)| sample.sync)
        .map(|(decode_index, _)| decode_index)
        .collect();
    assert_eq!(decode_raps, [0, 12, 24, 36, 48]);
    let reordered = table
        .samples()
        .iter()
        .enumerate()
        .filter(|(position, sample)| sample.decode_index != *position)
        .count();
    assert!(reordered > 0, "B-frames reorder some samples");
    Ok(())
}

/// The open group of pictures, the bridge part's carried note and the phase
/// 2 review's R4 ruling. `h264_opengop.mp4` is 24 frames of
/// `keyint=12:min-keyint=12:scenecut=0:bframes=2:open-gop=1`, read from the
/// stream's own NAL units and never from `demux`:
///
/// - the `stss` marks the one-based samples 1 and 12, decode positions 0
///   and 11, so `random_access` is true at presentation 0 and 12;
/// - the length-prefixed NAL types of sample 0 are 6 then 5, a recovery
///   SEI and an IDR, so a decode starts there;
/// - the NAL types of sample 11 are 6 then 1, a recovery SEI and a
///   non-IDR I picture, so the container marks an open group's leading
///   picture that no decode may start at;
/// - every other sample is 1 alone.
///
/// The clip's decode order presentation times are the ffprobe list 0, 1536,
/// 512, 1024, 2560, 2048, 3584, 3072, 5120, 4096, 4608, 6144, 5632, 7168,
/// 6656, 7680, 9216, 8192, 8704, 10752, 9728, 10240, 11776, 11264 ticks of
/// the 12800 timescale, so decode position 11 is presentation 12.
#[test]
fn an_open_gop_stss_sample_is_not_a_start_point() -> TestResult {
    let input = fixture("h264_opengop.mp4")?;
    let (table, track) = assert_matches_boxes(&input, VideoCodec::H264)?;
    assert_eq!(table.samples().len(), 24);
    let format = reference_length_size(&track)?;
    let SampleFormat::LengthPrefixed { length_size } = format else {
        return Err("the clip is length prefixed".into());
    };
    let length_size = usize::from(length_size);
    let nal_types = |position: usize| -> TestResult<Vec<u8>> {
        let sample = table
            .samples()
            .get(position)
            .ok_or_else(|| "sample {position} is outside the table".to_string())?;
        let bytes = sample_bytes(&table, &input, sample)?;
        let mut kinds = Vec::new();
        let mut at = 0usize;
        while at < bytes.len() {
            let mut length = 0usize;
            for offset in 0..length_size {
                length = length << 8 | usize::from(byte(bytes, at + offset)?);
            }
            kinds.push(byte(bytes, at + length_size)? & 0x1F);
            at += length_size + length;
        }
        Ok(kinds)
    };
    assert_eq!(nal_types(0)?, [6, 5], "a recovery SEI then the IDR");
    assert_eq!(nal_types(12)?, [6, 1], "a recovery SEI then a non-IDR I");
    assert_eq!(nal_types(1)?, [1], "a P or B picture alone");
    let random_access: Vec<usize> = table
        .samples()
        .iter()
        .enumerate()
        .filter(|(_, sample)| sample.random_access)
        .map(|(position, _)| position)
        .collect();
    assert_eq!(random_access, [0, 12], "the stss claim, presentation order");
    let starts: Vec<usize> = table
        .samples()
        .iter()
        .enumerate()
        .filter(|(_, sample)| sample.starts_decode)
        .map(|(position, _)| position)
        .collect();
    assert_eq!(starts, [0], "only the IDR starts a decode");
    let open_group = table
        .samples()
        .get(12)
        .ok_or_else(|| "sample 12 is outside the table".to_string())?;
    assert_eq!(open_group.decode_index, 11);
    assert!(open_group.random_access, "the container marks it");
    assert!(!open_group.starts_decode, "the stream does not");
    Ok(())
}

/// One start code framed sample from its NAL headers, each followed by one
/// payload byte so no unit is empty.
fn start_code_sample(headers: &[&[u8]]) -> Vec<u8> {
    let mut sample = Vec::new();
    for header in headers {
        sample.extend_from_slice(&[0, 0, 0, 1]);
        sample.extend_from_slice(header);
        sample.push(0x80);
    }
    sample
}

/// A start needs the codec's whole parameter set family before its picture,
/// the phase 2 pass 2 review's S3. The header bytes are written from H.264
/// 7.3.1, `forbidden_zero_bit`, two bits of `nal_ref_idc` and five of
/// `nal_unit_type`, so 0x67 is an SPS, 7, 0x68 a PPS, 8, and 0x65 an IDR
/// slice, 5. HEVC's two byte header of 7.3.1.2 puts `nal_unit_type` in bits
/// 1 to 6 of the first byte, so 0x40 is a VPS, 32, 0x42 an SPS, 33, 0x44 a
/// PPS, 34, and 0x26 an IDR_W_RADL slice, 19, each with
/// `nuh_temporal_id_plus1` 1 in the second byte.
#[test]
fn a_start_needs_every_parameter_set_of_its_codec() {
    let format = SampleFormat::StartCodes;
    let h264 = |headers: &[&[u8]]| {
        sample_head(&start_code_sample(headers), VideoCodec::H264, format).parameter_sets
    };
    assert!(h264(&[&[0x67], &[0x68], &[0x65]]), "SPS and PPS");
    assert!(!h264(&[&[0x67], &[0x65]]), "an SPS alone");
    assert!(!h264(&[&[0x68], &[0x65]]), "a PPS alone");
    assert!(
        !h264(&[&[0x65], &[0x67], &[0x68]]),
        "parameter sets after the picture start nothing"
    );
    let hevc = |headers: &[&[u8]]| {
        sample_head(&start_code_sample(headers), VideoCodec::H265, format).parameter_sets
    };
    assert!(hevc(&[
        &[0x40, 0x01],
        &[0x42, 0x01],
        &[0x44, 0x01],
        &[0x26, 0x01]
    ]));
    assert!(
        !hevc(&[&[0x42, 0x01], &[0x44, 0x01], &[0x26, 0x01]]),
        "no VPS"
    );
    assert!(
        !hevc(&[&[0x40, 0x01], &[0x44, 0x01], &[0x26, 0x01]]),
        "no SPS"
    );
    assert!(
        !hevc(&[&[0x40, 0x01], &[0x42, 0x01], &[0x26, 0x01]]),
        "no PPS"
    );
}

/// The HEVC picture types the bridge's RASL rule reads, H.265 Table 7-1:
/// RASL_N 8 and RASL_R 9 are RASL leading pictures, CRA_NUT 21 is a CRA, and
/// BLA_W_LP 16 and IDR_W_RADL 19 are IRAP pictures that are neither. The
/// header byte is the type shifted left by one, so 0x10, 0x12, 0x2A, 0x20
/// and 0x26. H.264 has no RASL picture and no CRA.
#[test]
fn the_head_names_rasl_and_cra_pictures() {
    let format = SampleFormat::StartCodes;
    let head = |header: u8| {
        sample_head(
            &start_code_sample(&[&[header, 0x01]]),
            VideoCodec::H265,
            format,
        )
    };
    for (header, rasl, cra, starts) in [
        (0x10, true, false, false),
        (0x12, true, false, false),
        (0x2A, false, true, true),
        (0x20, false, false, true),
        (0x26, false, false, true),
        // RADL_R, 7, is a leading picture a decode from its IRAP keeps.
        (0x0E, false, false, false),
    ] {
        let found = head(header);
        assert_eq!(found.rasl_leading, rasl, "header {header:#x}");
        assert_eq!(found.cra, cra, "header {header:#x}");
        assert_eq!(found.starts_decode, starts, "header {header:#x}");
    }
    // The same first byte read as H.264 is a slice type, never RASL or CRA.
    let h264 = sample_head(&start_code_sample(&[&[0x65]]), VideoCodec::H264, format);
    assert!(h264.starts_decode && !h264.rasl_leading && !h264.cra);
}

/// The flag 1 fixture, `h264_flag1.h264`, crafted by `craft_flag1.py`
/// beside it: three groups of four 64 by 64 High profile pictures with the
/// decode order IDR, P, B, B per group and composition offsets 0, 4, 2 and
/// 6, so the presentation order is IDR, B, P, B and the table reorders by
/// one. The second group's IDR carries `no_output_of_prior_pics_flag` 1,
/// C.4.4, and the first and third carry 0, R11. The stream signals no
/// reorder bound, so `reorder_frames` is none and the bridge starts from
/// this table's own measured depth.
#[test]
fn the_flag1_fixture_marks_its_discarding_idr() -> TestResult {
    let table = demux(&fixture("h264_flag1.h264")?, VideoCodec::H264)?;
    let samples = table.samples();
    assert_eq!(samples.len(), 12);
    // An Annex B stream carries no times, so each presentation time is the
    // presentation position, and the order is the pictures' own POC.
    let presentations: Vec<i64> = samples.iter().map(|sample| sample.pts).collect();
    assert_eq!(presentations, [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]);
    let decode_of: Vec<usize> = samples.iter().map(|sample| sample.decode_index).collect();
    // The decode order is IDR, P, B, B per group: the presentation
    // positions 0, 2, 1, 3 within each group of 4.
    assert_eq!(decode_of, [0, 2, 1, 3, 4, 6, 5, 7, 8, 10, 9, 11]);
    let discards: Vec<bool> = samples
        .iter()
        .map(|sample| sample.no_output_of_prior_pics)
        .collect();
    // The flag 1 IDR is the second group's, decode position 4,
    // presentation 4. The others carry the flag 0.
    assert_eq!(
        discards,
        [
            false, false, false, false, true, false, false, false, false, false, false, false
        ]
    );
    assert_eq!(table.codec_config().reorder_frames, None);
    Ok(())
}

/// The HEVC flag 1 fixture, `hevc_flag1.h265`, crafted by `craft_hevc.py`
/// beside it: three groups of four 64 by 64 Main profile pictures with the
/// decode order IRAP, P, P, P per group and composition offsets 0, 2, 4
/// and 6, so the table reorders by one. The second group's IDR carries
/// `no_output_of_prior_pics_flag` 1 in its slice header, 7.3.6.1, and the
/// third group opens with an end of sequence NAL unit and a CRA, which
/// C.5.2.2 makes `NoOutputOfPriorPicsFlag` 1 whatever the slice header's
/// own flag says. The CRA also carries `NoRaslOutputFlag` 1, 8.1.3.
#[test]
fn the_hevc_flag1_fixture_marks_its_discarding_iraps() -> TestResult {
    let table = demux(&fixture("hevc_flag1.h265")?, VideoCodec::H265)?;
    let samples = table.samples();
    assert_eq!(samples.len(), 12);
    // An Annex B stream carries no times, so each presentation time is the
    // presentation position, and the order is the pictures' own POC.
    let presentations: Vec<i64> = samples.iter().map(|sample| sample.pts).collect();
    assert_eq!(presentations, [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]);
    let decode_of: Vec<usize> = samples.iter().map(|sample| sample.decode_index).collect();
    // The decode order is IRAP, P, P, P per group: the presentation
    // positions 0, 2, 1, 3 within each group of 4.
    assert_eq!(decode_of, [0, 2, 1, 3, 4, 6, 5, 7, 8, 10, 9, 11]);
    let discards: Vec<bool> = samples
        .iter()
        .map(|sample| sample.no_output_of_prior_pics)
        .collect();
    // The flag 1 IDR is the second group's, decode position 4,
    // presentation 4, and the CRA after the end of sequence NAL unit is
    // the third group's, decode position 8, presentation 8. The slice
    // header of the CRA carries the flag 0, so only the C.5.2.2 rule marks
    // it. The others carry the flag 0.
    assert_eq!(
        discards,
        [
            false, false, false, false, true, false, false, false, true, false, false, false
        ]
    );
    let rasl: Vec<bool> = samples.iter().map(|sample| sample.no_rasl_output).collect();
    assert_eq!(
        rasl,
        [
            true, false, false, false, true, false, false, false, true, false, false, false
        ],
        "every IRAP picture carries NoRaslOutputFlag 1, 8.1.3, the CRA \
         through the end of sequence NAL unit before it"
    );
    // The stream's own SPS signals its measured reorder of one.
    assert_eq!(table.codec_config().reorder_frames, Some(1));
    Ok(())
}

/// The R16 stream, `hevc_eos_cra.h265`: an IDR group, an end of sequence
/// NAL unit, and a CRA group whose leading pictures are RASL, so the CRA
/// carries `NoRaslOutputFlag` 1, 8.1.3, and its RASL pictures are dropped
/// in every decode. The demux still tables the RASL pictures, because an
/// earlier random access point exists, and the bridge refuses to plan them
/// by name.
#[test]
fn the_eos_cra_fixture_marks_its_cra_and_tables_its_rasl() -> TestResult {
    let table = demux(&fixture("hevc_eos_cra.h265")?, VideoCodec::H265)?;
    let samples = table.samples();
    assert_eq!(samples.len(), 9);
    let decode_of: Vec<usize> = samples.iter().map(|sample| sample.decode_index).collect();
    // The decode order is IDR, P, P, P, CRA, RASL, RASL, P, P, and the
    // CRA's group carries lsb 6 to 10, so the RASL pictures display before
    // their CRA.
    assert_eq!(decode_of, [0, 2, 1, 3, 6, 5, 4, 8, 7]);
    let cra = samples
        .iter()
        .find(|sample| sample.decode_index == 4)
        .ok_or("no CRA row")?;
    assert!(
        cra.no_rasl_output,
        "the CRA after the end of sequence marks"
    );
    let rasls: Vec<bool> = samples
        .iter()
        .filter(|sample| sample.decode_index == 5 || sample.decode_index == 6)
        .map(|sample| sample.no_output_of_prior_pics)
        .collect();
    assert_eq!(rasls, [false, false], "the RASL pictures carry no flag");
    Ok(())
}

/// The flag 1 MP4, `h264_flag1.mp4`, the same twelve pictures with one
/// access unit per sample and the parameter sets before each IDR sample's
/// own, so the MP4 path's avcC scan reads each IDR's flag from its slice
/// header. The marks are the Annex B fixture's own.
#[test]
fn the_flag1_mp4_marks_its_discarding_idr() -> TestResult {
    let table = demux(&fixture("h264_flag1.mp4")?, VideoCodec::H264)?;
    let samples = table.samples();
    assert_eq!(samples.len(), 12);
    let discards: Vec<bool> = samples
        .iter()
        .map(|sample| sample.no_output_of_prior_pics)
        .collect();
    assert_eq!(
        discards,
        [
            false, false, false, false, true, false, false, false, false, false, false, false
        ]
    );
    let starts: Vec<bool> = samples.iter().map(|sample| sample.starts_decode).collect();
    assert_eq!(
        starts,
        [
            true, false, false, false, true, false, false, false, true, false, false, false
        ]
    );
    Ok(())
}

/// The HEVC flag 1 MP4, `hevc_flag1.mp4`, the same twelve pictures with one
/// access unit per sample, the parameter sets before each IRAP sample's own
/// and the end of sequence NAL unit riding the CRA sample, so the MP4
/// path's hvcC scan reads each IRAP's flag from its slice header and the
/// sample walk reads the end of sequence fact. The marks are the Annex B
/// fixture's own, `hevc_flag1.h265`.
#[test]
fn the_hevc_flag1_mp4_marks_its_discarding_iraps() -> TestResult {
    let table = demux(&fixture("hevc_flag1.mp4")?, VideoCodec::H265)?;
    let samples = table.samples();
    assert_eq!(samples.len(), 12);
    let discards: Vec<bool> = samples
        .iter()
        .map(|sample| sample.no_output_of_prior_pics)
        .collect();
    // The flag 1 IDR is the second group's, and the CRA after the end of
    // sequence NAL unit is the third group's, which C.5.2.2 marks whatever
    // its own slice header says. The same two marks the Annex B fixture
    // carries.
    assert_eq!(
        discards,
        [
            false, false, false, false, true, false, false, false, true, false, false, false
        ]
    );
    let rasl: Vec<bool> = samples.iter().map(|sample| sample.no_rasl_output).collect();
    assert_eq!(
        rasl,
        [
            true, false, false, false, true, false, false, false, true, false, false, false
        ],
        "every IRAP picture carries NoRaslOutputFlag 1, 8.1.3, the CRA \
         through the end of sequence NAL unit riding its own sample"
    );
    let starts: Vec<bool> = samples.iter().map(|sample| sample.starts_decode).collect();
    assert_eq!(
        starts,
        [
            true, false, false, false, true, false, false, false, true, false, false, false
        ]
    );
    // The record's own SPS signals the measured reorder of one.
    assert_eq!(table.codec_config().reorder_frames, Some(1));
    Ok(())
}

/// The D1 stream, `hevc_cra_flag1.h265`, crafted by `craft_hevc.py` beside
/// it: an IDR group of four and a mid-stream CRA group whose CRA carries
/// `no_output_of_prior_pics_flag` 1 in its slice header with no end of
/// sequence NAL unit before it. The CRA is neither the stream's first
/// picture nor one after an end of sequence, so it has `NoRaslOutputFlag`
/// 0, 8.1.3, and C.5.2.2 derives its `NoOutputOfPriorPicsFlag` 0, 7.4.7.1
/// giving the header bit its meaning for an IDR or BLA only.
#[test]
fn the_mid_stream_cra_with_its_own_flag_1_is_unmarked() -> TestResult {
    let table = demux(&fixture("hevc_cra_flag1.h265")?, VideoCodec::H265)?;
    let samples = table.samples();
    assert_eq!(samples.len(), 8);
    let decode_of: Vec<usize> = samples.iter().map(|sample| sample.decode_index).collect();
    // The decode order is IDR, P, P, P, CRA, RASL, P, P with the CRA
    // group carrying lsb 9, 10, 12 and 14, so the RASL picture displays
    // before its CRA and the presentations are the POCs.
    assert_eq!(decode_of, [0, 2, 1, 3, 5, 4, 6, 7]);
    let cra = samples
        .iter()
        .find(|sample| sample.decode_index == 4)
        .ok_or("no CRA row")?;
    assert!(
        !cra.no_output_of_prior_pics,
        "the CRA's own flag 1 names no discard"
    );
    assert!(
        !cra.no_rasl_output,
        "a mid-stream CRA keeps its RASL pictures"
    );
    let idr = samples
        .iter()
        .find(|sample| sample.decode_index == 0)
        .ok_or("no IDR row")?;
    assert!(!idr.no_output_of_prior_pics, "the IDR's flag is 0");
    assert!(idr.no_rasl_output, "an IDR carries NoRaslOutputFlag 1");
    Ok(())
}

/// The D1 stream as an MP4, `hevc_cra_flag1.mp4`, the same pictures with
/// the parameter sets in the record's arrays and composition offsets
/// matching the POC order, so the hvcC scan reads the mid-stream CRA's
/// slice header and its header bit marks nothing. The CRA displays after
/// its RASL picture, so it is the presentation row whose decode index is
/// 4.
#[test]
fn the_mid_stream_cra_mp4_is_unmarked_like_its_stream() -> TestResult {
    let table = demux(&fixture("hevc_cra_flag1.mp4")?, VideoCodec::H265)?;
    let samples = table.samples();
    assert_eq!(samples.len(), 8);
    let cra = samples
        .iter()
        .find(|sample| sample.decode_index == 4)
        .ok_or("no CRA row")?;
    assert!(
        !cra.no_output_of_prior_pics,
        "the CRA's own flag 1 names no discard"
    );
    assert!(
        !cra.no_rasl_output,
        "a mid-stream CRA keeps its RASL pictures"
    );
    let starts: Vec<bool> = samples.iter().map(|sample| sample.starts_decode).collect();
    assert_eq!(
        starts,
        [true, false, false, false, false, true, false, false],
        "the RASL picture starts no decode"
    );
    Ok(())
}

/// The MP4 walk's marks are the byte stream walk's, D2: every row of each
/// MP4 table carries the same `starts_decode`, `no_output_of_prior_pics`
/// and `no_rasl_output` as the same pictures' Annex B table. The rows
/// compare by decode index, because the two tables' presentation orders
/// need not align row for row, the CRA group's composition offsets being
/// its own.
#[test]
fn the_mp4_walk_marks_what_the_byte_stream_walk_marks() -> TestResult {
    for (mp4, stream, codec) in [
        ("h264_flag1.mp4", "h264_flag1.h264", VideoCodec::H264),
        ("hevc_flag1.mp4", "hevc_flag1.h265", VideoCodec::H265),
        (
            "hevc_cra_flag1.mp4",
            "hevc_cra_flag1.h265",
            VideoCodec::H265,
        ),
    ] {
        let from_mp4 = demux(&fixture(mp4)?, codec)?;
        let from_stream = demux(&fixture(stream)?, codec)?;
        assert_eq!(
            from_mp4.samples().len(),
            from_stream.samples().len(),
            "{mp4}"
        );
        for decode in 0..from_mp4.samples().len() {
            let mp4_sample = from_mp4
                .samples()
                .iter()
                .find(|sample| sample.decode_index == decode)
                .ok_or("no MP4 row at the decode index")?;
            let stream_sample = from_stream
                .samples()
                .iter()
                .find(|sample| sample.decode_index == decode)
                .ok_or("no byte stream row at the decode index")?;
            assert_eq!(
                mp4_sample.starts_decode, stream_sample.starts_decode,
                "starts_decode of decode index {decode} of {mp4}"
            );
            assert_eq!(
                mp4_sample.no_output_of_prior_pics, stream_sample.no_output_of_prior_pics,
                "no_output_of_prior_pics of decode index {decode} of {mp4}"
            );
            assert_eq!(
                mp4_sample.no_rasl_output, stream_sample.no_rasl_output,
                "no_rasl_output of decode index {decode} of {mp4}"
            );
        }
    }
    Ok(())
}

/// A CRA picture first in the bitstream, `hevc_first_cra.mp4`, the D2
/// first row: 8.1.3 infers its `NoRaslOutputFlag` 1 and C.5.2.2 its
/// `NoOutputOfPriorPicsFlag` 1, so the MP4 walk seeds the end of sequence
/// fact at the codec and marks it like the byte stream walk does.
#[test]
fn the_first_cra_mp4_row_marks_its_no_rasl_output() -> TestResult {
    let table = demux(&fixture("hevc_first_cra.mp4")?, VideoCodec::H265)?;
    let samples = table.samples();
    assert_eq!(samples.len(), 4);
    let cra = samples.first().ok_or("no CRA row")?;
    assert!(cra.no_rasl_output, "the first picture's CRA marks");
    assert!(
        cra.no_output_of_prior_pics,
        "C.5.2.2 marks the waiting as discarded"
    );
    let trailing: Vec<bool> = samples
        .iter()
        .skip(1)
        .map(|sample| sample.no_rasl_output)
        .collect();
    assert_eq!(trailing, [false, false, false], "no trailing picture marks");
    Ok(())
}

/// The in band HEVC flag 1 MP4, `hevc_flag1_inband.mp4`, an hev1 entry
/// whose hvcC record carries no arrays, the parameter sets riding each
/// IRAP sample's own, R19. The marks are the record form's own. The
/// description is still the record the file carries, because the samples
/// are length prefixed and the WebCodecs HEVC registration reads a
/// description's absence as Annex B chunks.
#[test]
fn the_hevc_in_band_mp4_marks_its_discarding_iraps() -> TestResult {
    let table = demux(&fixture("hevc_flag1_inband.mp4")?, VideoCodec::H265)?;
    let samples = table.samples();
    assert_eq!(samples.len(), 12);
    let discards: Vec<bool> = samples
        .iter()
        .map(|sample| sample.no_output_of_prior_pics)
        .collect();
    assert_eq!(
        discards,
        [
            false, false, false, false, true, false, false, false, true, false, false, false
        ]
    );
    let config = table.codec_config();
    let described = config.description.as_deref().ok_or("no description")?;
    // The record is the file's own, 23 fixed bytes with numOfArrays 0.
    assert_eq!(described.len(), 23);
    assert_eq!(described.get(22).copied(), Some(0), "numOfArrays");
    assert!(
        config
            .codec_string
            .as_deref()
            .is_some_and(|text| text.starts_with("hev1.")),
        "{:?}",
        config.codec_string
    );
    // The entry kind renamed to the out of band form: the record still
    // carries no sets, so the configuration refuses by name.
    let input = fixture("hevc_flag1_inband.mp4")?;
    let at = input
        .windows(4)
        .position(|window| window == b"hev1")
        .ok_or("no entry kind")?;
    let mut renamed = input.clone();
    let slot = renamed
        .get_mut(at..at + 4)
        .ok_or("the entry kind is four bytes")?;
    slot.copy_from_slice(b"hvc1");
    let error = demux(&renamed, VideoCodec::H265)
        .err()
        .ok_or("the renamed entry opens")?;
    assert!(
        error.to_string().contains("no sequence parameter set"),
        "{error}"
    );
    // The same record with a numOfArrays of 1 and no array behind it is
    // truncated, a demux refusal and never a fallback to the samples, S1.
    let mut truncated = input.clone();
    let at = truncated
        .windows(4)
        .position(|window| window == b"hvcC")
        .ok_or("no hvcC box")?;
    let slot = truncated
        .get_mut(at + 4 + 22..at + 4 + 23)
        .ok_or("the record carries byte 22")?;
    slot.copy_from_slice(&[1]);
    let error = demux(&truncated, VideoCodec::H265)
        .err()
        .ok_or("the truncated record opens")?;
    assert!(error.to_string().contains("ends early"), "{error}");
    Ok(())
}

/// The pass 9 D1 case: an hvcC record must parse whole before its SPS
/// returns. A declared fourth array with no bytes behind the three valid
/// ones is a refusal even though the walk already found the SPS, for the
/// out of band entry and for the in band rename of it, and the unchanged
/// record is the control. The arrays are the VPS, the SPS and the PPS, so
/// numOfArrays at record byte 22 is 3, ISO/IEC 14496-15 8.3.3.1.
#[test]
fn an_hvcc_record_parses_whole_before_its_sps_returns() -> TestResult {
    let input = fixture("hevc_flag1.mp4")?;
    assert_eq!(demux(&input, VideoCodec::H265)?.samples().len(), 12);
    let body = input
        .windows(4)
        .position(|window| window == b"hvcC")
        .ok_or("no hvcC box")?
        + 4;
    assert_eq!(byte(&input, body + 22)?, 3, "numOfArrays");
    let declared_fourth = |arrays: u8| -> TestResult<Vec<u8>> {
        let mut bytes = input.clone();
        *bytes
            .get_mut(body + 22)
            .ok_or("the record carries byte 22")? = arrays;
        Ok(bytes)
    };
    let error = demux(&declared_fourth(4)?, VideoCodec::H265)
        .err()
        .ok_or("the fourth declared array was accepted")?;
    assert!(
        error.to_string().contains("the hvcC record ends early"),
        "{error}"
    );
    let mut renamed = declared_fourth(4)?;
    let at = renamed
        .windows(4)
        .position(|window| window == b"hvc1")
        .ok_or("no entry kind")?;
    renamed
        .get_mut(at..at + 4)
        .ok_or("the entry kind is four bytes")?
        .copy_from_slice(b"hev1");
    let error = demux(&renamed, VideoCodec::H265)
        .err()
        .ok_or("the renamed truncated record opens")?;
    assert!(
        error.to_string().contains("the hvcC record ends early"),
        "{error}"
    );
    Ok(())
}

/// The pass 9 D1 generated forms: a fourth declared array whose NAL body
/// is cut short and one whose 16-bit length field is cut off refuse after
/// the SPS was already found, for the out of band entry and for the in
/// band rename of it.
#[test]
fn a_truncated_later_array_refuses_after_the_sps() -> TestResult {
    for name in [
        "hevc_truncated_fourth_array.mp4",
        "hevc_truncated_fourth_length.mp4",
    ] {
        let input = fixture(name)?;
        let error = demux(&input, VideoCodec::H265)
            .err()
            .ok_or_else(|| format!("{name} opens"))?;
        assert!(
            error.to_string().contains("the hvcC record ends early"),
            "{name}: {error}"
        );
        let mut renamed = input.clone();
        let at = renamed
            .windows(4)
            .position(|window| window == b"hvc1")
            .ok_or("no entry kind")?;
        renamed
            .get_mut(at..at + 4)
            .ok_or("the entry kind is four bytes")?
            .copy_from_slice(b"hev1");
        let error = demux(&renamed, VideoCodec::H265)
            .err()
            .ok_or_else(|| format!("{name} opens renamed"))?;
        assert!(
            error.to_string().contains("the hvcC record ends early"),
            "{name}: {error}"
        );
    }
    Ok(())
}

/// The in band H.264 flag 1 MP4, `h264_flag1_inband.mp4`, an avc3 entry
/// whose avcC record carries no arrays and whose SPS and PPS ride each IDR
/// sample's own, R19. The marks are the record form's own, and the
/// description is still the record the file carries, the WebCodecs AVC
/// registration reading a description's absence as Annex B chunks. An avc1
/// entry of the same record is still refused, its sample entry naming the
/// out of band form.
#[test]
fn the_h264_in_band_mp4_marks_its_discarding_idr() -> TestResult {
    let input = fixture("h264_flag1_inband.mp4")?;
    let table = demux(&input, VideoCodec::H264)?;
    let samples = table.samples();
    assert_eq!(samples.len(), 12);
    let discards: Vec<bool> = samples
        .iter()
        .map(|sample| sample.no_output_of_prior_pics)
        .collect();
    assert_eq!(
        discards,
        [
            false, false, false, false, true, false, false, false, false, false, false, false
        ]
    );
    let config = table.codec_config();
    let described = config.description.as_deref().ok_or("no description")?;
    // The record is the file's own, eleven fixed bytes with no arrays: the
    // SPS count and the picture parameter set count are both 0, and the
    // extension the profile 100 record requires follows them.
    assert_eq!(described.len(), 11);
    assert_eq!(
        described.get(5).copied().map(|byte| byte & 0x1F),
        Some(0),
        "numOfSequenceParameterSets"
    );
    assert_eq!(
        described.get(6).copied(),
        Some(0),
        "numOfPictureParameterSets"
    );
    assert!(
        config
            .codec_string
            .as_deref()
            .is_some_and(|text| text.starts_with("avc3.")),
        "{:?}",
        config.codec_string
    );
    // The entry kind renamed to the out of band form: the record still
    // carries no sets, so the configuration refuses by name.
    let at = input
        .windows(4)
        .position(|window| window == b"avc3")
        .ok_or("no entry kind")?;
    let mut renamed = input.clone();
    let slot = renamed
        .get_mut(at..at + 4)
        .ok_or("the entry kind is four bytes")?;
    slot.copy_from_slice(b"avc1");
    let error = demux(&renamed, VideoCodec::H264)
        .err()
        .ok_or("the renamed entry opens")?;
    assert!(
        error.to_string().contains("no sequence parameter set"),
        "{error}"
    );
    Ok(())
}

/// The S3 form, `h264_sets_on_delta.mp4`: the delta sample after the first
/// IDR carries the distinct PPS 1, which the second and third groups' IDR
/// samples reference, so a set no start sample carried is still all a
/// later IDR has. The avc3 record carries no arrays and the first sample
/// carries the SPS and the PPS 0 its own picture uses, so the first start
/// is a conforming random access. The marks are the record form's own
/// only when the walk reads every sample's leading parameter sets in
/// decode order.
#[test]
fn a_delta_sample_s_parameter_sets_reach_the_later_idr() -> TestResult {
    let input = fixture("h264_sets_on_delta.mp4")?;
    let track = reference_mp4(&input)?;
    let table = demux(&input, VideoCodec::H264)?;
    let samples = table.samples();
    assert_eq!(samples.len(), 12);
    let discards: Vec<bool> = samples
        .iter()
        .map(|sample| sample.no_output_of_prior_pics)
        .collect();
    assert_eq!(
        discards,
        [
            false, false, false, false, true, false, false, false, false, false, false, false
        ]
    );
    // Every referenced parameter set is available before first use,
    // H.264 7.4.2.2. The first sample leads with the SPS and the PPS 0 its
    // own picture uses. The delta sample leads with the distinct PPS 1,
    // whose id is the ue(1) form of 7.3.2.2 against the ue(0) form the
    // first sample carries, and the later IDR samples carry no parameter
    // sets of their own, so their PPS 1 can only come from the delta.
    let first = sample_nal_units(&input, &track, 0)?;
    let kinds: Vec<u8> = first
        .iter()
        .map(|nal| nal_kind(&track, nal))
        .collect::<TestResult<_>>()?;
    assert_eq!(kinds, [7, 8, 5]);
    // The H.264 NAL header is one byte, so the payload starts at index 1.
    assert_eq!(
        byte(first.get(1).ok_or("no PPS in the first sample")?, 1)? >> 7,
        1,
        "PPS 0"
    );
    let delta = sample_nal_units(&input, &track, 1)?;
    let kinds: Vec<u8> = delta
        .iter()
        .map(|nal| nal_kind(&track, nal))
        .collect::<TestResult<_>>()?;
    assert_eq!(kinds, [8, 1]);
    assert_eq!(
        byte(delta.first().ok_or("no PPS in the delta sample")?, 1)? >> 5,
        0b010,
        "PPS 1"
    );
    let later = sample_nal_units(&input, &track, 4)?;
    let kinds: Vec<u8> = later
        .iter()
        .map(|nal| nal_kind(&track, nal))
        .collect::<TestResult<_>>()?;
    assert_eq!(kinds, [5]);
    Ok(())
}

/// The S3 form for HEVC, `hevc_sets_on_delta.mp4`: the delta sample after
/// the first IRAP carries the distinct PPS 1, which the second and third
/// groups' IRAP samples reference, so a set no start sample carried is
/// still all a later IRAP has. The hev1 record carries no arrays and the
/// first sample carries the VPS, the SPS and the PPS 0 its own picture
/// uses, so the first start is a conforming random access.
#[test]
fn a_delta_sample_s_parameter_sets_reach_the_later_irap() -> TestResult {
    let input = fixture("hevc_sets_on_delta.mp4")?;
    let track = reference_mp4(&input)?;
    let table = demux(&input, VideoCodec::H265)?;
    let samples = table.samples();
    assert_eq!(samples.len(), 12);
    let discards: Vec<bool> = samples
        .iter()
        .map(|sample| sample.no_output_of_prior_pics)
        .collect();
    assert_eq!(
        discards,
        [
            false, false, false, false, true, false, false, false, false, false, false, false
        ]
    );
    // Every referenced parameter set is available before first use,
    // H.265 7.4.2.4.2. The first sample leads with the VPS, the SPS and
    // the PPS 0 its own picture uses. The delta sample leads with the
    // distinct PPS 1, whose id is the ue(1) form of 7.3.2.3.1 against the
    // ue(0) form the first sample carries, and the later IRAP samples
    // carry no parameter sets of their own, so their PPS 1 can only come
    // from the delta.
    let first = sample_nal_units(&input, &track, 0)?;
    let kinds: Vec<u8> = first
        .iter()
        .map(|nal| nal_kind(&track, nal))
        .collect::<TestResult<_>>()?;
    assert_eq!(kinds, [32, 33, 34, 19]);
    assert_eq!(
        byte(first.get(2).ok_or("no PPS in the first sample")?, 2)? >> 7,
        1,
        "PPS 0"
    );
    let delta = sample_nal_units(&input, &track, 1)?;
    let kinds: Vec<u8> = delta
        .iter()
        .map(|nal| nal_kind(&track, nal))
        .collect::<TestResult<_>>()?;
    assert_eq!(kinds, [34, 1]);
    assert_eq!(
        byte(delta.first().ok_or("no PPS in the delta sample")?, 2)? >> 5,
        0b010,
        "PPS 1"
    );
    let later = sample_nal_units(&input, &track, 4)?;
    let kinds: Vec<u8> = later
        .iter()
        .map(|nal| nal_kind(&track, nal))
        .collect::<TestResult<_>>()?;
    assert_eq!(kinds, [19]);
    Ok(())
}

/// The S2 form, `h264_truncated_pps.mp4`: an avc1 record whose SPS parses
/// and whose picture parameter set is cut off after its length field, so
/// the discard scan's seeding fails. The walk carries on into the samples'
/// own sets, and the second IDR's flag 1 marks as the record form's does.
#[test]
fn a_truncated_record_leaves_the_marks_to_the_samples() -> TestResult {
    let table = demux(&fixture("h264_truncated_pps.mp4")?, VideoCodec::H264)?;
    let samples = table.samples();
    assert_eq!(samples.len(), 12);
    let discards: Vec<bool> = samples
        .iter()
        .map(|sample| sample.no_output_of_prior_pics)
        .collect();
    assert_eq!(
        discards,
        [
            false, false, false, false, true, false, false, false, false, false, false, false
        ]
    );
    Ok(())
}

/// The signalled bound fixture, `h264_flag1_signal4.h264`, the same
/// pictures with a VUI bitstream restriction whose
/// `max_num_reorder_frames` is 4, E.2.1. The table still reorders by one,
/// so the bridge's starting depth is the signalled bound, R11's raise.
#[test]
fn the_signalled_bound_fixture_signals_four() -> TestResult {
    let table = demux(&fixture("h264_flag1_signal4.h264")?, VideoCodec::H264)?;
    let samples = table.samples();
    assert_eq!(samples.len(), 12);
    let decode_of: Vec<usize> = samples.iter().map(|sample| sample.decode_index).collect();
    assert_eq!(decode_of, [0, 2, 1, 3, 4, 6, 5, 7, 8, 10, 9, 11]);
    let discards: Vec<bool> = samples
        .iter()
        .map(|sample| sample.no_output_of_prior_pics)
        .collect();
    assert_eq!(
        discards,
        [
            false, false, false, false, true, false, false, false, false, false, false, false
        ]
    );
    assert_eq!(table.codec_config().reorder_frames, Some(4));
    Ok(())
}

/// The decoder's output reorder bound each clip signals, which the bridge
/// models its decoder with, the phase 2 pass 2 review's D3. x264 with
/// `bframes=2` writes a VUI bitstream restriction with
/// max_num_reorder_frames 2, H.264 E.1.1, and x265 with the same B-frame
/// count writes sps_max_num_reorder_pics 2, H.265 7.3.2.2. `ffprobe
/// -show_entries stream=has_b_frames`, which ffmpeg sets from those fields,
/// reports 2 for both clips. Every container of one stream reads the same
/// parameter sets, and MPEG-2 has no such field.
#[test]
fn the_reorder_bound_is_the_streams_own() -> TestResult {
    for (name, codec) in [
        ("h264_gop12.mp4", VideoCodec::H264),
        ("h264_gop12.h264", VideoCodec::H264),
        ("h264_gop12.m2t", VideoCodec::H264),
        ("hevc_main.mp4", VideoCodec::H265),
        ("hevc_main.h265", VideoCodec::H265),
        ("hevc_opengop.mp4", VideoCodec::H265),
    ] {
        let table = demux(&fixture(name)?, codec)?;
        assert_eq!(table.codec_config().reorder_frames, Some(2), "{name}");
    }
    let mpeg2 = demux(&fixture("mpeg2_gop4.m2v")?, VideoCodec::Mpeg2)?;
    assert_eq!(mpeg2.codec_config().reorder_frames, None);
    Ok(())
}

/// The anamorphic clip, the phase 2 review's D2 case. `h264_sar.mp4` is
/// `testsrc2=size=720x480` with `setsar=8/9`, so a decoder reports
/// displayWidth 640 for the 8:9 aspect while the stream's coded columns stay
/// 720. The conformance window crops nothing, so the visible rectangle the
/// copy writes is 720 by 480 either way.
#[test]
fn an_anamorphic_stream_converts_at_its_coded_columns() -> TestResult {
    let input = fixture("h264_sar.mp4")?;
    let table = demux(&input, VideoCodec::H264)?;
    assert_eq!(
        table.codec_config().coded_size,
        FrameSize {
            width: 720,
            height: 480
        }
    );
    assert_eq!(
        table.codec_config().visible_size,
        FrameSize {
            width: 720,
            height: 480
        }
    );
    assert_eq!(table.samples().len(), 4);
    Ok(())
}

/// The audio track of `h264_audio.mp4` interleaves its chunks with the video
/// chunks, so the chunk walk of stsc and stco is exercised across tracks.
#[test]
fn ac3_mp4_with_an_audio_track_keeps_the_video_table() -> TestResult {
    let input = fixture("h264_audio.mp4")?;
    let (table, _) = assert_matches_boxes(&input, VideoCodec::H264)?;
    assert_eq!(table.samples().len(), 24);
    assert!(table.codec_config().has_audio);
    Ok(())
}

#[test]
fn ac3_mp4_hevc_table_follows_its_boxes() -> TestResult {
    let input = fixture("hevc_main.mp4")?;
    let (table, _) = assert_matches_boxes(&input, VideoCodec::H265)?;
    // 16 frames with keyint=8, min-keyint=8 and a closed group.
    assert_eq!(table.samples().len(), 16);
    assert_eq!(presentation_raps(&table), [0, 8]);
    Ok(())
}

// ---------------------------------------------------------------------------
// AC4, MPEG-TS and Annex B
// ---------------------------------------------------------------------------

/// AC4. `h264_gop12.m2t` is `h264_gop12.mp4` copied into a transport stream.
#[test]
fn ac4_mpeg_ts_gives_the_mp4_table() -> TestResult {
    let reference = fixture("h264_gop12.mp4")?;
    let input = fixture("h264_gop12.m2t")?;
    let table = assert_same_table(&reference, &input, VideoCodec::H264, VideoContainer::MpegTs)?;
    // Rec. ITU-T H.222.0 (08/2023) 2.4.3.7, PTS counts a 90 kHz clock.
    assert_eq!(table.timescale(), NonZeroU32::new(90_000));
    assert_eq!(table.samples().len(), 60);
    Ok(())
}

/// AC4. The same stream copied with an offset that puts the 33-bit PTS wrap
/// thirteen frames in. A reader that does not unwrap the clock orders the
/// frames after the wrap before the ones ahead of it.
#[test]
fn ac4_mpeg_ts_across_a_pts_wrap_gives_the_mp4_table() -> TestResult {
    let reference = fixture("h264_gop12.mp4")?;
    let input = fixture("h264_gop12_wrap.m2t")?;
    let pts = reference_ts_pts(&input)?;
    let wraps = pts
        .windows(2)
        .filter(|pair| matches!(pair, [a, b] if b < a && a - b > 1 << 32))
        .count();
    assert_eq!(wraps, 1, "the clip wraps the PTS exactly once");
    let table = assert_same_table(&reference, &input, VideoCodec::H264, VideoContainer::MpegTs)?;
    assert_eq!(table.timescale(), NonZeroU32::new(90_000));
    Ok(())
}

/// AC4. `h264_gop12.h264` is the same stream written as an Annex B byte
/// stream, which carries no presentation times.
#[test]
fn ac4_annex_b_gives_the_mp4_table() -> TestResult {
    let reference = fixture("h264_gop12.mp4")?;
    let input = fixture("h264_gop12.h264")?;
    let table = assert_same_table(&reference, &input, VideoCodec::H264, VideoContainer::AnnexB)?;
    assert_eq!(table.timescale(), None);
    assert_eq!(table.codec_config().sample_format, SampleFormat::StartCodes);
    assert_eq!(table.codec_config().description, None);
    Ok(())
}

#[test]
fn ac4_hevc_mpeg_ts_and_annex_b_give_the_mp4_table() -> TestResult {
    let reference = fixture("hevc_main.mp4")?;
    let ts = fixture("hevc_main.m2t")?;
    assert_same_table(&reference, &ts, VideoCodec::H265, VideoContainer::MpegTs)?;
    let annex_b = fixture("hevc_main.h265")?;
    assert_same_table(
        &reference,
        &annex_b,
        VideoCodec::H265,
        VideoContainer::AnnexB,
    )?;
    Ok(())
}

#[test]
fn ac4_mpeg_ts_with_an_audio_stream_names_it() -> TestResult {
    let reference = fixture("h264_audio.mp4")?;
    let input = fixture("h264_audio.m2t")?;
    let table = assert_same_table(&reference, &input, VideoCodec::H264, VideoContainer::MpegTs)?;
    assert!(table.codec_config().has_audio);
    Ok(())
}

/// AC4 with pictures of three slices and one IDR in 100 frames, so an access
/// unit spans several coded slices and x264's 5-bit pic_order_cnt_lsb, two a
/// frame, wraps six times, Rec. ITU-T H.264 (08/2024) 7.4.1.2.4 and 8.2.1.1.
/// A splitter that starts a picture at every slice, or that loses
/// PicOrderCntMsb, gives a different table.
#[test]
fn ac4_multi_slice_pictures_and_a_wrapping_poc() -> TestResult {
    let reference = fixture("h264_slices.mp4")?;
    let annex_b = fixture("h264_slices.h264")?;
    let table = assert_same_table(
        &reference,
        &annex_b,
        VideoCodec::H264,
        VideoContainer::AnnexB,
    )?;
    assert_eq!(table.samples().len(), 100);
    assert_eq!(presentation_raps(&table), [0]);
    let ts = fixture("h264_slices.m2t")?;
    assert_same_table(&reference, &ts, VideoCodec::H264, VideoContainer::MpegTs)?;
    Ok(())
}

/// AC4 with a B-frame pyramid, review pass 4 S1. The middle B-frame of each
/// three is a reference picture, nal_ref_idc above 0, so its slices carry
/// dec_ref_pic_marking after the list 1 half of ref_pic_list_modification,
/// Rec. ITU-T H.264 (08/2024) 7.3.3, and x264 writes adaptive marking there.
/// Every route gives the MP4 table.
#[test]
fn ac4_b_frame_pyramid_gives_the_mp4_table() -> TestResult {
    let reference = fixture("h264_bpyramid.mp4")?;
    let annex_b = fixture("h264_bpyramid.h264")?;
    let table = assert_same_table(
        &reference,
        &annex_b,
        VideoCodec::H264,
        VideoContainer::AnnexB,
    )?;
    assert_eq!(table.samples().len(), 48);
    assert_eq!(presentation_raps(&table), [0, 24]);
    let ts = fixture("h264_bpyramid.m2t")?;
    assert_same_table(&reference, &ts, VideoCodec::H264, VideoContainer::MpegTs)?;
    let (mp4, _) = assert_matches_boxes(&reference, VideoCodec::H264)?;
    assert_eq!(mp4.samples().len(), 48);
    Ok(())
}

/// AC4 for pic_order_cnt_type 2, which x264 writes with no B-frames, with a
/// 4-bit frame_num that wraps in 40 frames, 8.2.1.3. Every picture of this
/// clip is a reference picture, so it exercises 8-11 and the reference arm of
/// 8-12. The non-reference arm is `poc_type_2_non_reference_arm` in h264.rs.
#[test]
fn ac4_poc_type_2_follows_frame_num() -> TestResult {
    let reference = fixture("h264_poc2.mp4")?;
    let input = fixture("h264_poc2.h264")?;
    let table = assert_same_table(&reference, &input, VideoCodec::H264, VideoContainer::AnnexB)?;
    assert_eq!(table.samples().len(), 40);
    Ok(())
}

/// AC4 for HEVC with one IRAP picture in 80 frames and a 6-bit
/// slice_pic_order_cnt_lsb of one a frame, so PicOrderCntMsb has to carry the
/// count across the wrap at frame 64, Rec. ITU-T H.265 (07/2024) 8.3.1.
#[test]
fn ac4_hevc_wrapping_poc() -> TestResult {
    let reference = fixture("hevc_poc.mp4")?;
    let input = fixture("hevc_poc.h265")?;
    let table = assert_same_table(&reference, &input, VideoCodec::H265, VideoContainer::AnnexB)?;
    assert_eq!(table.samples().len(), 80);
    assert_eq!(presentation_raps(&table), [0]);
    Ok(())
}

/// AC4 with a trailing_zero_8bits byte, Rec. ITU-T H.264 (08/2024) B.1.1, at
/// the end of every PES packet. The zero is not part of the next access
/// unit's start code prefix, so each access unit still commences in its own
/// PES packet and keeps its PTS, Rec. ITU-T H.222.0 (08/2023) 2.4.3.7.
#[test]
fn ac4_mpeg_ts_with_trailing_zero_bytes_gives_the_mp4_table() -> TestResult {
    let reference = fixture("h264_gop12.mp4")?;
    let input = fixture("h264_gop12_trailing_zero.m2t")?;
    assert_same_table(&reference, &input, VideoCodec::H264, VideoContainer::MpegTs)?;
    let reference = fixture("hevc_main.mp4")?;
    let input = fixture("hevc_main_trailing_zero.m2t")?;
    assert_same_table(&reference, &input, VideoCodec::H265, VideoContainer::MpegTs)?;
    Ok(())
}

/// The pad byte is the top-level list's alone, S1 of the phase 1 review. A
/// nested box list that runs one zero byte past its last child is a
/// truncated child, refused, because the pad byte of PS3.5 A.4 is appended
/// after the whole stream's last box. `moov` is extended one byte past its
/// own last child, with a zero byte there.
#[test]
fn a_nested_one_byte_overrun_is_still_refused() -> TestResult {
    let mp4 = fixture("h264_gop12.mp4")?;
    let moov = boxes(&mp4, 0, mp4.len())?
        .into_iter()
        .find(|box_| &box_.kind == b"moov")
        .ok_or("no moov box")?;
    // The last child of moov ends exactly at moov's end, so a size one
    // larger puts exactly one zero byte after it.
    let last_child_end = boxes(&mp4, moov.body, moov.end)?
        .last()
        .ok_or("no child box")?
        .end;
    assert_eq!(
        last_child_end, moov.end,
        "moov's last child ends at moov's end"
    );
    let start = moov.body - 8;
    let size = moov.end - start;
    let mut overrun = mp4.clone();
    overrun
        .get_mut(start..start + 4)
        .ok_or("the moov size field is out of range")?
        .copy_from_slice(&u32::try_from(size + 1)?.to_be_bytes());
    overrun.push(0);
    let error = demux(&overrun, VideoCodec::H264)
        .err()
        .ok_or("a nested one byte overrun was accepted")?;
    assert!(matches!(error, VideoError::Truncated { .. }), "{error:?}");
    Ok(())
}

/// The same refusal at a lookup's own list: `find` walks a parent's children
/// for every required box, so `mdia` runs one zero byte past its last child
/// and every ancestor is grown with it, leaving the pushed byte as mdia's
/// remainder and no outer list's. The udta box is dropped first so that the
/// track is moov's last child and the growth overlaps no sibling.
#[test]
fn a_nested_overrun_at_a_lookup_is_still_refused() -> TestResult {
    let mp4 = fixture("h264_gop12.mp4")?;
    let moov = boxes(&mp4, 0, mp4.len())?
        .into_iter()
        .find(|box_| &box_.kind == b"moov")
        .ok_or("no moov box")?;
    let moov_start = moov.body - 8;
    let moov_children = boxes(&mp4, moov.body, moov.end)?;
    // Dropping the last child removes exactly that box.
    let udta = moov_children.last().copied().ok_or("no moov child")?;
    assert_eq!(&udta.kind, b"udta", "udta is moov's last child");
    let trak = moov_children
        .iter()
        .find(|box_| &box_.kind == b"trak")
        .copied()
        .ok_or("no trak box")?;
    // Each grown box is its parent's last child, so the growth overlaps no
    // sibling, and mdia's own last child ends at mdia's end before the
    // growth.
    let mdia = boxes(&mp4, trak.body, trak.end)?
        .last()
        .copied()
        .ok_or("no mdia box")?;
    assert_eq!(&mdia.kind, b"mdia", "mdia is trak's last child");
    let minf = boxes(&mp4, mdia.body, mdia.end)?
        .last()
        .copied()
        .ok_or("no minf box")?;
    assert_eq!(&minf.kind, b"minf", "minf is mdia's last child");
    assert_eq!(minf.end, mdia.end, "mdia's last child ends at mdia's end");

    // Drop the udta box, grow trak and mdia by one each, and push the one
    // zero byte that is then only mdia's remainder.
    let mut grown = mp4
        .get(..udta.body - 8)
        .ok_or("the udta box is out of range")?
        .to_vec();
    grow_size_by_one(&mut grown, trak.body - 8)?;
    grow_size_by_one(&mut grown, mdia.body - 8)?;
    // moov's size loses the udta box and gains the one growth byte.
    let moov_size = udta.body - 8 - moov_start + 1;
    grown
        .get_mut(moov_start..moov_start + 4)
        .ok_or("the moov size field is out of range")?
        .copy_from_slice(&u32::try_from(moov_size)?.to_be_bytes());
    grown.push(0);

    let error = demux(&grown, VideoCodec::H264)
        .err()
        .ok_or("a nested one byte overrun at a lookup was accepted")?;
    assert!(matches!(error, VideoError::Truncated { .. }), "{error:?}");
    Ok(())
}

/// One zero byte inserted where `avc1` and `stsd` end in h264_gop12.mp4,
/// every containing box's size field grown to cover it, and `avc1` grown
/// too when `entry` is set, so the byte is the stsd entry list's remainder
/// when `entry` is false and the visual sample entry's own child list's
/// remainder when it is true, never an outer list's. In this clip `avc1`
/// and `stsd` both end where `stts` starts and mdat precedes moov, so no
/// stco offset moves. The stsd entry list and the visual sample entry's own
/// child list are walked by `children` with the nested rule, S1 of the
/// phase 1 fix round 2 review, so one zero byte past their last entry is a
/// truncated child and never the pad byte of PS3.5 A.4, which is the
/// top-level list's alone.
fn stsd_or_entry_overrun(entry: bool) -> TestResult<Vec<u8>> {
    let mp4 = fixture("h264_gop12.mp4")?;
    let moov = boxes(&mp4, 0, mp4.len())?
        .into_iter()
        .find(|box_| &box_.kind == b"moov")
        .ok_or("no moov box")?;
    let trak = boxes(&mp4, moov.body, moov.end)?
        .into_iter()
        .find(|box_| &box_.kind == b"trak")
        .ok_or("no trak box")?;
    let mdia = require(&mp4, trak, b"mdia")?;
    let minf = require(&mp4, mdia, b"minf")?;
    let stbl = require(&mp4, minf, b"stbl")?;
    let stsd = require(&mp4, stbl, b"stsd")?;
    // stsd's body is the version, flags and entry count, then the entries.
    let avc1 = boxes(&mp4, stsd.body + 8, stsd.end)?
        .into_iter()
        .find(|box_| &box_.kind == b"avc1")
        .ok_or("no avc1 box")?;
    assert_eq!(avc1.end, stsd.end, "avc1 ends where stsd ends");
    // stsd is stbl's first child and the next child starts where stsd ends,
    // so the inserted byte sits between stsd and stts inside no sibling.
    let stbl_children = boxes(&mp4, stbl.body, stbl.end)?;
    assert_eq!(
        &stbl_children.first().ok_or("no stbl child")?.kind,
        b"stsd",
        "stsd is stbl's first child"
    );
    assert_eq!(
        stbl_children.get(1).ok_or("no second stbl child")?.body - 8,
        stsd.end,
        "stbl's second child starts where stsd ends"
    );

    let mut grown = mp4.clone();
    for start in [
        moov.body - 8,
        trak.body - 8,
        mdia.body - 8,
        minf.body - 8,
        stbl.body - 8,
        stsd.body - 8,
    ] {
        grow_size_by_one(&mut grown, start)?;
    }
    if entry {
        grow_size_by_one(&mut grown, avc1.body - 8)?;
    }
    grown.insert(stsd.end, 0);
    Ok(grown)
}

/// S1 of the phase 1 fix round 2 review. The stsd entry list runs one zero
/// byte past avc1, with grown stsd, stbl, minf, mdia, trak and moov covering
/// the byte, and the refusal is the truncated child rule, so the stsd walk's
/// own `top_level` flag is pinned false. Under that flag flipped true the
/// same stream demuxes as the reference table's file.
#[test]
fn a_nested_overrun_in_the_stsd_entry_list_is_still_refused() -> TestResult {
    let error = demux(&stsd_or_entry_overrun(false)?, VideoCodec::H264)
        .err()
        .ok_or("a one byte overrun of the stsd entry list was accepted")?;
    assert!(matches!(error, VideoError::Truncated { .. }), "{error:?}");
    Ok(())
}

/// The same at the visual sample entry's own child list: avc1 is grown too,
/// so the byte sits after avc1's btrt child, as the remainder of avc1's
/// child list, and the stsd entry list is exactly full, which pins the
/// visual entry walk's own `top_level` flag false and no other call's.
#[test]
fn a_nested_overrun_in_the_visual_sample_entry_is_still_refused() -> TestResult {
    let error = demux(&stsd_or_entry_overrun(true)?, VideoCodec::H264)
        .err()
        .ok_or("a one byte overrun of the visual sample entry was accepted")?;
    assert!(matches!(error, VideoError::Truncated { .. }), "{error:?}");
    Ok(())
}

/// One box's 32-bit size field, grown by one.
fn grow_size_by_one(bytes: &mut [u8], start: usize) -> TestResult {
    let grown = u32::try_from(usize::try_from(be32(bytes, start)?)? + 1)?;
    bytes
        .get_mut(start..start + 4)
        .ok_or("size field out of range")?
        .copy_from_slice(&grown.to_be_bytes());
    Ok(())
}

/// The pad byte of the F-241 lead amendment of 2026-11-12, in this
/// decoder's reading of PS3.5 A.4, which requires even-length items and
/// lets the last fragment be padded but does not give the pad value for an
/// MPEG-2 stream: the
/// encapsulated stream of an odd-length video carries exactly one trailing
/// zero byte after its last complete box, packet or start code. Each
/// demuxer accepts that one byte and gives the unpadded table, and the
/// boxes and packets, whose lengths are checked exactly, refuse two. The
/// start-code demuxers strip trailing zeros from their last unit already,
/// so the padded Annex B stream gives the same table without a new rule.
///
/// The stream padded is odd itself, as a conformant writer's is. The MP4
/// ends with a free box whose one body byte makes it odd, and the Annex B
/// stream ends with one real trailing_zero_8bits byte, Rec. ITU-T H.264
/// (08/2024) B.1.1. A transport stream is a whole number of 188 byte packets
/// and so is never odd, so its fixture is the even stream with the rule's
/// one byte, which no conformant writer appends there.
#[test]
fn one_trailing_pad_byte_is_accepted_and_two_are_refused() -> TestResult {
    let mp4 = fixture("h264_gop12.mp4")?;
    // A real odd-length stream: a free box of nine bytes, whose one body
    // byte is the odd one, after the moov box. The free box is ignored, so
    // the table is the reference table's.
    let mut odd_stream = mp4.clone();
    odd_stream.extend_from_slice(&9_u32.to_be_bytes());
    odd_stream.extend_from_slice(b"free");
    odd_stream.push(0);
    assert_eq!(odd_stream.len() % 2, 1, "the stream is odd");
    let mut padded = odd_stream.clone();
    padded.push(0);
    assert_same_table(&mp4, &padded, VideoCodec::H264, VideoContainer::Mp4)?;
    let mut two = padded;
    two.push(0);
    let error = demux(&two, VideoCodec::H264)
        .err()
        .ok_or("two trailing bytes were accepted by the MP4 demuxer")?;
    assert!(matches!(error, VideoError::Truncated { .. }), "{error:?}");

    let ts = fixture("h264_gop12.m2t")?;
    let mut odd = ts.clone();
    odd.push(0);
    assert_same_table(&mp4, &odd, VideoCodec::H264, VideoContainer::MpegTs)?;
    let mut two = ts;
    two.extend_from_slice(&[0, 0]);
    let error = demux(&two, VideoCodec::H264)
        .err()
        .ok_or("two trailing bytes were accepted by the transport stream demuxer")?;
    assert!(matches!(error, VideoError::Truncated { .. }), "{error:?}");

    // The MPEG-2 program stream and bare PES demuxers, F-242's, take the
    // same one byte. The program stream fixture ends exactly at its padding
    // packet's last byte, so the pad byte is the stream's remainder, and the
    // bare PES fixture's declared length already runs to the end of file.
    let reference = fixture("mpeg2_gop4.mp4")?;
    let program = fixture("mpeg2_gop4.mpg")?;
    let mut odd = program.clone();
    odd.push(0);
    assert_same_table(
        &reference,
        &odd,
        VideoCodec::Mpeg2,
        VideoContainer::ProgramStream,
    )?;
    let mut two = program;
    two.extend_from_slice(&[0, 0]);
    let error = demux(&two, VideoCodec::Mpeg2)
        .err()
        .ok_or("two trailing bytes were accepted by the program stream demuxer")?;
    assert!(matches!(error, VideoError::Truncated { .. }), "{error:?}");
    let bare = fixture("mpeg2_gop4.pes")?;
    let mut odd = bare.clone();
    odd.push(0);
    assert_same_table(&reference, &odd, VideoCodec::Mpeg2, VideoContainer::BarePes)?;
    let mut two = bare;
    two.extend_from_slice(&[0, 0]);
    let error = demux(&two, VideoCodec::Mpeg2)
        .err()
        .ok_or("two trailing bytes were accepted by the bare PES demuxer")?;
    assert!(matches!(error, VideoError::Truncated { .. }), "{error:?}");

    // An odd Annex B stream: one real trailing_zero_8bits byte of B.1.1,
    // then the A.4 pad byte.
    let annex_b = fixture("h264_gop12.h264")?;
    let mut odd = annex_b;
    odd.push(0);
    let mut padded = odd;
    padded.push(0);
    assert_same_table(&mp4, &padded, VideoCodec::H264, VideoContainer::AnnexB)?;
    Ok(())
}

/// The 188-byte packets of a transport stream with their PID, Rec. ITU-T
/// H.222.0 (08/2023) Table 2-2.
fn ts_packets(input: &[u8]) -> TestResult<Vec<(u16, &[u8])>> {
    input
        .chunks(188)
        .map(|packet| Ok((be16(packet, 1)? & 0x1FFF, packet)))
        .collect()
}

/// The PID whose first PES packet opens with a video stream_id, Table 2-22.
fn video_pid(input: &[u8]) -> TestResult<u16> {
    for (pid, packet) in ts_packets(input)? {
        if byte(packet, 1)? & 0x40 != 0 && bytes_at(packet, 4, 4)? == [0, 0, 1, 0xE0] {
            return Ok(pid);
        }
    }
    Err("no video PID".into())
}

/// 2.4.3.3: a duplicate packet repeats the one before it with the same
/// continuity_counter, and a decoder keeps one copy, so the table is the
/// same. A missing packet breaks the count, so the stream is refused.
#[test]
fn duplicate_and_missing_transport_packets() -> TestResult {
    let input = fixture("h264_gop12.m2t")?;
    let pid = video_pid(&input)?;
    let packets = ts_packets(&input)?;
    // A video packet that continues a PES packet, so it starts no unit.
    let target = packets
        .iter()
        .position(|(packet_pid, packet)| {
            *packet_pid == pid && byte(packet, 1).is_ok_and(|flags| flags & 0x40 == 0)
        })
        .ok_or("no continuation packet")?;
    let mut duplicated = Vec::new();
    let mut dropped = Vec::new();
    for (number, (_, packet)) in packets.iter().enumerate() {
        duplicated.extend_from_slice(packet);
        if number == target {
            duplicated.extend_from_slice(packet);
        } else {
            dropped.extend_from_slice(packet);
        }
    }
    let original = demux(&input, VideoCodec::H264)?;
    let with_duplicate = demux(&duplicated, VideoCodec::H264)?;
    assert_eq!(with_duplicate.samples(), original.samples());
    for sample in original.samples() {
        assert_eq!(
            with_duplicate.sample_data(&duplicated, sample),
            original.sample_data(&input, sample)
        );
    }
    let error = demux(&dropped, VideoCodec::H264)
        .err()
        .ok_or("a missing packet was accepted")?;
    assert!(matches!(error, VideoError::Malformed { .. }), "{error:?}");
    assert!(error.to_string().contains("continuity_counter"), "{error}");
    Ok(())
}

/// Annex A: a PSI section whose CRC_32 does not check is refused. In the
/// first PID 0 packet, with no adaptation field and a pointer_field of 0, the
/// PAT's program_number follows the four byte packet header, the pointer
/// field and the eight byte section header, at byte 4 + 1 + 8.
#[test]
fn a_section_failing_its_crc_is_refused() -> TestResult {
    let mut input = fixture("h264_gop12.m2t")?;
    let pat = ts_packets(&input)?
        .iter()
        .position(|(pid, _)| *pid == 0)
        .ok_or("no PAT packet")?
        * 188;
    assert_eq!(byte(&input, pat + 3)? & 0x30, 0x10, "payload only");
    assert_eq!(byte(&input, pat + 4)?, 0, "pointer_field 0");
    if let Some(value) = input.get_mut(pat + 4 + 1 + 8) {
        *value ^= 0x01;
    }
    let error = demux(&input, VideoCodec::H264)
        .err()
        .ok_or("a bad CRC was accepted")?;
    assert!(error.to_string().contains("CRC_32"), "{error}");
    Ok(())
}

/// ISO/IEC 14496-12:2012 8.6.1.3 gives offsets no meaning in version 2.
#[test]
fn an_undefined_composition_offset_version_is_refused() -> TestResult {
    let mut input = fixture("h264_gop12.mp4")?;
    let offset = composition_offset_box(&input)?.body;
    let version = input
        .get_mut(offset)
        .ok_or("ctts version byte out of range")?;
    *version = 2;
    let error = demux(&input, VideoCodec::H264)
        .err()
        .ok_or("version 2 was accepted")?;
    assert!(matches!(
        error,
        VideoError::Malformed {
            structure: "MP4 composition offset box",
            reason: "a version other than 0 or 1",
        }
    ));
    Ok(())
}

/// A version 0 ctts offset with its top bit set is unsigned under ISO/IEC
/// 14496-12 and negative under the QuickTime File Format, so the two read a
/// different frame order and the demuxer refuses rather than choose.
#[test]
fn an_ambiguous_composition_offset_is_refused() -> TestResult {
    let mut input = fixture("h264_gop12.mp4")?;
    let ctts = composition_offset_box(&input)?;
    // Version 0, then the first run's offset at body + 8 + 4.
    let edits = [
        (ctts.body, 0u8),
        (ctts.body + 12, 0x80),
        (ctts.body + 13, 0),
        (ctts.body + 14, 0),
        (ctts.body + 15, 0),
    ];
    for (at, value) in edits {
        if let Some(slot) = input.get_mut(at) {
            *slot = value;
        }
    }
    let error = demux(&input, VideoCodec::H264)
        .err()
        .ok_or("an ambiguous offset was accepted")?;
    assert!(error.to_string().contains("QuickTime"), "{error}");
    Ok(())
}

fn composition_offset_box(input: &[u8]) -> TestResult<Mp4Box> {
    let top = boxes(input, 0, input.len())?;
    let moov = top
        .into_iter()
        .find(|candidate| &candidate.kind == b"moov")
        .ok_or("no moov")?;
    let trak = require(input, moov, b"trak")?;
    let stbl = require(
        input,
        require(input, require(input, trak, b"mdia")?, b"minf")?,
        b"stbl",
    )?;
    require(input, stbl, b"ctts")
}

/// Two samples at one presentation time have no order. `h264_poc2.mp4` has no
/// ctts box, so setting every stts delta to 0 gives all 40 samples time 0.
#[test]
fn samples_sharing_a_presentation_time_are_refused() -> TestResult {
    let mut input = fixture("h264_poc2.mp4")?;
    let top = boxes(&input, 0, input.len())?;
    let moov = top
        .into_iter()
        .find(|candidate| &candidate.kind == b"moov")
        .ok_or("no moov")?;
    let trak = require(&input, moov, b"trak")?;
    let stbl = require(
        &input,
        require(&input, require(&input, trak, b"mdia")?, b"minf")?,
        b"stbl",
    )?;
    assert!(child(&input, stbl, b"ctts")?.is_none());
    let stts = require(&input, stbl, b"stts")?;
    for run in 0..entry_count(&input, stts)? {
        let delta = stts.body + 8 + run * 8 + 4;
        for at in delta..delta + 4 {
            if let Some(value) = input.get_mut(at) {
                *value = 0;
            }
        }
    }
    assert_eq!(
        demux(&input, VideoCodec::H264).err(),
        Some(VideoError::DuplicatePresentationTime { pts: 0 })
    );
    Ok(())
}

/// Rec. ITU-T H.222.0 (08/2023) 2.4.3.7: a PTS refers to the first access unit
/// that commences in its PES packet. With two access units a packet, the
/// second, decode index 1, has none, and the table refuses rather than
/// inventing one.
#[test]
fn an_access_unit_without_a_pts_is_refused() -> TestResult {
    let input = fixture("h264_gop12_two_per_pes.m2t")?;
    assert_eq!(
        demux(&input, VideoCodec::H264).err(),
        Some(VideoError::MissingTimestamp { decode_index: 1 })
    );
    Ok(())
}

// Independent transport stream reader, Rec. ITU-T H.222.0 (08/2023) Table 2-2
// for the packet header, Table 2-6 for the adaptation field length and Table
// 2-21 for the PES header. It returns the PTS of every PES packet that starts
// on a PID whose payload opens with a video stream_id, 0xE0 to 0xEF in Table
// 2-22.
fn reference_ts_pts(input: &[u8]) -> TestResult<Vec<u64>> {
    let mut pts = Vec::new();
    for packet in input.chunks(188) {
        let flags = byte(packet, 1)?;
        if flags & 0x40 == 0 {
            continue;
        }
        let control = (byte(packet, 3)? >> 4) & 0x03;
        let start = if control & 0x02 != 0 {
            5 + usize::from(byte(packet, 4)?)
        } else {
            4
        };
        let Some(payload) = packet.get(start..) else {
            continue;
        };
        if payload.get(0..3) != Some(&[0, 0, 1][..]) || !(0xE0..=0xEF).contains(&byte(payload, 3)?)
        {
            continue;
        }
        if byte(payload, 7)? & 0x80 == 0 {
            return Err("a video PES without a PTS".into());
        }
        // PTS[32..30], PTS[29..15] and PTS[14..0], each followed by a marker.
        let high = u64::from(byte(payload, 9)? >> 1) & 0x07;
        let middle = u64::from(be16(payload, 10)? >> 1);
        let low = u64::from(be16(payload, 12)? >> 1);
        pts.push(high << 30 | middle << 15 | low);
    }
    Ok(pts)
}

// ---------------------------------------------------------------------------
// AC5, MPEG-2, and the refusals that name F-242
// ---------------------------------------------------------------------------

/// AC5. 12 frames with `-g 4 -bf 2`, so the table has B-frames and an open
/// group, in MP4, in a transport stream and as a bare elementary stream.
#[test]
fn ac5_mpeg2_tables_in_mp4_ts_and_elementary_stream() -> TestResult {
    let reference = fixture("mpeg2_gop4.mp4")?;
    let (table, _) = assert_matches_boxes(&reference, VideoCodec::Mpeg2)?;
    assert_eq!(table.samples().len(), 12);
    assert_eq!(table.codec_config().sample_format, SampleFormat::StartCodes);
    let ts = fixture("mpeg2_gop4.m2t")?;
    assert_same_table(&reference, &ts, VideoCodec::Mpeg2, VideoContainer::MpegTs)?;
    let es = fixture("mpeg2_gop4.m2v")?;
    let es_table = assert_same_table(&reference, &es, VideoCodec::Mpeg2, VideoContainer::Mpeg2Es)?;
    assert_eq!(es_table.timescale(), None);
    Ok(())
}

/// AC5. With no group of pictures header, 6.2.2, the display order is
/// temporal_reference counted modulo 1024, 6.3.9. `mpeg2_tr_wrap.m2v` numbers
/// the twelve frames of `mpeg2_gop4.m2v` from 1020, so the count passes 1023.
#[test]
fn ac5_mpeg2_temporal_reference_wraps_without_group_headers() -> TestResult {
    let reference = fixture("mpeg2_gop4.mp4")?;
    let input = fixture("mpeg2_tr_wrap.m2v")?;
    assert!(
        !input.windows(4).any(|window| window == [0, 0, 1, 0xB8]),
        "no group header"
    );
    assert_same_table(
        &reference,
        &input,
        VideoCodec::Mpeg2,
        VideoContainer::Mpeg2Es,
    )?;
    Ok(())
}

/// AC6, the hand-derived table of the elementary stream, from the fixture's
/// bytes. `mpeg2_gop4.m2v` holds 12 coded pictures at the picture start code
/// prefixes 42, 1465, 2397, 2965, 3608, 5083, 5512, 5992, 7491, 8229, 9020
/// and 10462, with sequence headers at 0, 3566, 5950 and 8978 and group of
/// pictures headers at 34, 3600, 5984 and 9012. The pictures in decode order
/// are I, B, P, B, I, P, B, I, P, B, I, P with temporal references 0, 3, 1,
/// 2, 2, 0, 1, 2, 0, 1, 1, 0, so the four groups display as temporal
/// reference 0, 1, 2, 3 within each group and the presentation order is the
/// decode indices 0, 2, 3, 1, 5, 6, 4, 8, 9, 7, 11, 10. The intra pictures
/// are the decode indices 0, 4, 7 and 10, which display at the positions 0,
/// 6, 9 and 11. No container here carries a per-sample time for this stream,
/// so each presentation time is the position.
#[test]
fn ac6_the_elementary_stream_table_is_the_hand_derived_one() -> TestResult {
    let input = fixture("mpeg2_gop4.m2v")?;
    let table = demux(&input, VideoCodec::Mpeg2)?;
    let samples = table.samples();
    assert_eq!(samples.len(), 12);
    // The access units in decode order, each from its sequence or picture
    // start code to the next one's 0x000001 prefix. Byte 7490 is a zero
    // byte before the prefix at 7491, which 5.2.3 lets be the last slice's
    // own bits, so it stays in the access unit before it, F-242 slice 6.
    // The table lists its samples in presentation order, so the expected
    // ranges are these taken in the hand-derived presentation order below.
    let decode_ranges: [Range<usize>; 12] = [
        0..1465,
        1465..2397,
        2397..2965,
        2965..3566,
        3566..5083,
        5083..5512,
        5512..5950,
        5950..7491,
        7491..8229,
        8229..8978,
        8978..10462,
        10462..11150,
    ];
    let presentation = [0usize, 2, 3, 1, 5, 6, 4, 8, 9, 7, 11, 10];
    let decode_of: Vec<usize> = samples.iter().map(|sample| sample.decode_index).collect();
    assert_eq!(decode_of, presentation);
    let expected: Vec<Range<usize>> = presentation
        .iter()
        .filter_map(|index| decode_ranges.get(*index).cloned())
        .collect();
    assert_eq!(expected.len(), 12);
    let ranges: Vec<Range<usize>> = samples.iter().map(|sample| sample.range.clone()).collect();
    assert_eq!(ranges, expected);
    let random_access: Vec<bool> = samples.iter().map(|sample| sample.random_access).collect();
    assert_eq!(
        random_access,
        [
            true, false, false, false, false, false, true, false, false, true, false, true
        ]
    );
    let times: Vec<i64> = samples.iter().map(|sample| sample.pts).collect();
    assert_eq!(times, (0..12).collect::<Vec<i64>>());
    assert_eq!(table.timescale(), None);
    Ok(())
}

/// AC6. The program stream and the bare PES give the same sample table as
/// the bare elementary stream. Both containers reassemble the same 11150
/// elementary bytes, `mpeg2_gop4.m2v` itself, so every sample has the same
/// bytes, the same presentation order, the same decode indices and the same
/// random access points, and neither carries presentation times.
#[test]
fn ac6_program_stream_and_bare_pes_give_the_elementary_stream_table() -> TestResult {
    let input = fixture("mpeg2_gop4.m2v")?;
    let es_table = demux(&input, VideoCodec::Mpeg2)?;
    for (name, container) in [
        ("mpeg2_gop4.mpg", VideoContainer::ProgramStream),
        ("mpeg2_gop4.pes", VideoContainer::BarePes),
    ] {
        let bytes = fixture(name)?;
        let table = demux(&bytes, VideoCodec::Mpeg2)?;
        assert_eq!(table.container(), container, "{name}");
        assert_eq!(table.samples(), es_table.samples(), "{name}");
        assert_eq!(table.timescale(), None, "{name}");
        assert_eq!(table.codec_config(), es_table.codec_config(), "{name}");
        for sample in table.samples() {
            assert_eq!(
                table.sample_data(&bytes, sample),
                es_table.sample_data(&input, sample),
                "{name} sample bytes"
            );
        }
    }
    Ok(())
}

/// The independent program stream reader behind AC6's recorded working, Rec.
/// ITU-T H.222.0 (08/2023) Table 2-39 for the pack header and Table 2-21 for
/// the PES header. It returns each video PES packet's payload as a byte
/// range of the input, with its PTS when the flags carry one.
fn reference_ps_pes(input: &[u8]) -> TestResult<Vec<(usize, usize, Option<u64>)>> {
    let mut found = Vec::new();
    let mut position = 0usize;
    while position < input.len() {
        if bytes_at(input, position, 3)? != [0, 0, 1] {
            return Err("a program stream byte outside any start code".into());
        }
        match byte(input, position + 3)? {
            0xBA => {
                // Table 2-39: 14 fixed bytes after the start code, then the
                // pack_stuffing_length bytes its last three bits count.
                let stuffing = byte(input, position + 13)? & 0x07;
                position += 14 + usize::from(stuffing);
            }
            0xBB | 0xBE => {
                let length = be16(input, position + 4)?;
                position += 6 + usize::from(length);
            }
            0xB9 => break,
            0xE0..=0xEF => {
                let length = usize::from(be16(input, position + 4)?);
                let flags = be16(input, position + 6)?;
                let header = usize::from(byte(input, position + 8)?);
                let start = position + 9 + header;
                let end = position + 6 + length;
                if end > input.len() {
                    return Err("a PES packet past the end of the stream".into());
                }
                // Table 2-21: the PTS is the first optional field, so it
                // starts at the PES_header_data_length byte's successor,
                // not at the payload.
                let pts = if (flags >> 6) & 0b10 != 0 {
                    let first = byte(input, position + 9)?;
                    let middle = be16(input, position + 10)?;
                    let last = be16(input, position + 12)?;
                    Some(
                        (u64::from(first >> 1) & 0x07) << 30
                            | u64::from(middle >> 1) << 15
                            | u64::from(last >> 1),
                    )
                } else {
                    None
                };
                found.push((start, end, pts));
                position = end;
            }
            other => return Err(format!("an unexpected stream_id {other:#x}").into()),
        }
    }
    Ok(found)
}

/// AC6's recorded working for `mpeg2_gop4.mpg`, read from the fixture's
/// bytes by the independent reader above and never by `demux`. The file
/// holds six video PES packets, one padding stream packet after them, and
/// one pack header and one system header before the first. The payloads
/// concatenate to the 11150 bytes of `mpeg2_gop4.m2v`. Only the five later
/// packets carry a PTS, and each refers to the access unit containing the
/// first picture start code that commences in its packet, 2.4.3.7: the
/// decode indices 2, 5, 8, 9 and 11. Those display at the positions 1, 4,
/// 7, 8 and 10, and every value equals 48600 ticks plus 3600 ticks, the 25
/// frames per second period of the 90 kHz clock, per display position.
#[test]
fn ac6_the_program_stream_s_timestamps_are_the_recorded_working() -> TestResult {
    let input = fixture("mpeg2_gop4.mpg")?;
    let es = fixture("mpeg2_gop4.m2v")?;
    let packets = reference_ps_pes(&input)?;
    assert_eq!(packets.len(), 6);
    let mut reassembled = Vec::new();
    for (start, end, _) in &packets {
        reassembled.extend_from_slice(bytes_at(&input, *start, end - start)?);
    }
    assert_eq!(reassembled, es, "the reassembled elementary stream");
    let pts: Vec<Option<u64>> = packets.iter().map(|(_, _, pts)| *pts).collect();
    assert_eq!(
        pts,
        [
            None,
            Some(52200),
            Some(63000),
            Some(73800),
            Some(77400),
            Some(84600)
        ]
    );
    // The payload starts in file coordinates and the payload lengths.
    let starts: Vec<usize> = packets.iter().map(|(start, _, _)| *start).collect();
    assert_eq!(starts, [42, 2077, 4125, 6173, 8221, 10269]);
    let payload_lengths: Vec<usize> = packets.iter().map(|(start, end, _)| end - start).collect();
    assert_eq!(payload_lengths, [2006, 2019, 2019, 2019, 2019, 1068]);
    // 2.4.3.7: the PTS refers to the access unit containing the first
    // picture start code that commences in the packet. The picture start
    // code prefixes of the elementary stream, from the hand-derived table.
    let anchors = [
        42usize, 1465, 2397, 2965, 3608, 5083, 5512, 5992, 7491, 8229, 9020, 10462,
    ];
    // Each packet's payload range in elementary stream coordinates.
    let mut es_start = 0usize;
    let mut stamped = Vec::new();
    for (_, length, pts) in packets
        .iter()
        .map(|(start, end, pts)| (*start, end - start, *pts))
    {
        let first = anchors
            .iter()
            .position(|anchor| *anchor >= es_start && *anchor < es_start + length);
        if let (Some(anchor_index), Some(pts)) = (first, pts) {
            stamped.push((anchor_index, pts));
        }
        es_start += length;
    }
    assert_eq!(
        stamped,
        [(2, 52200), (5, 63000), (8, 73800), (9, 77400), (11, 84600)]
    );
    // The presentation position of each decode index.
    let display = [0usize, 3, 1, 2, 6, 4, 5, 9, 7, 8, 11, 10];
    for (decode_index, pts) in stamped {
        let position = display
            .get(decode_index)
            .copied()
            .ok_or("a decode index outside the table")?;
        let expected = 48600u64 + 3600 * u64::try_from(position)?;
        assert_eq!(pts, expected, "decode index {decode_index}");
    }
    Ok(())
}

/// AC6. All five containers of the one stream agree: the same 12 samples in
/// the same presentation order, the same decode order and the same random
/// access points. The three elementary-stream framings carry no times and
/// are byte-identical per sample, the MP4 carries composition times on its
/// 12800 timescale and the transport stream PTS on its 90 kHz one, so the
/// rows compare on structure and the three framings also on bytes.
#[test]
fn ac6_all_five_containers_give_the_same_table() -> TestResult {
    let names = [
        ("mpeg2_gop4.mp4", VideoContainer::Mp4),
        ("mpeg2_gop4.m2t", VideoContainer::MpegTs),
        ("mpeg2_gop4.m2v", VideoContainer::Mpeg2Es),
        ("mpeg2_gop4.mpg", VideoContainer::ProgramStream),
        ("mpeg2_gop4.pes", VideoContainer::BarePes),
    ];
    let mut inputs = Vec::new();
    let mut tables = Vec::new();
    for (name, container) in names {
        let bytes = fixture(name)?;
        let table = demux(&bytes, VideoCodec::Mpeg2)?;
        assert_eq!(table.container(), container, "{name}");
        assert_eq!(table.samples().len(), 12, "{name}");
        inputs.push(bytes);
        tables.push(table);
    }
    let shape = |table: &SampleTable| -> Vec<(usize, bool)> {
        table
            .samples()
            .iter()
            .map(|sample| (sample.decode_index, sample.random_access))
            .collect()
    };
    let expected = shape(tables.get(2).ok_or("no elementary stream table")?);
    for (table, (name, _)) in tables.iter().zip(names.iter()) {
        assert_eq!(shape(table), expected, "{name}");
    }
    // The PTS order is the presentation order in every timed container.
    for (table, (name, _)) in tables.iter().zip(names.iter()) {
        let times: Vec<i64> = table.samples().iter().map(|sample| sample.pts).collect();
        let mut sorted = times.clone();
        sorted.sort_unstable();
        assert_eq!(times, sorted, "{name}");
    }
    // The three framings of the bare elementary stream are byte-identical.
    let bare = |number: usize| -> Option<Vec<Option<&[u8]>>> {
        let table = tables.get(number)?;
        let input = inputs.get(number)?;
        Some(
            table
                .samples()
                .iter()
                .map(|sample| table.sample_data(input, sample))
                .collect(),
        )
    };
    let reference = bare(2).ok_or("no elementary stream framing")?;
    for number in [3, 4] {
        let name = names.get(number).map_or("", |entry| entry.0);
        assert_eq!(
            bare(number).ok_or("a framing is missing")?,
            reference,
            "{name}"
        );
    }
    Ok(())
}

/// AC6. A pack header read as a PES is refused twice over. A program stream
/// whose first pack header has its '01' check bits flipped refuses at the
/// pack layer, and a bare PES stream that carries a pack start code inside
/// its video packet refuses at the PES layer, because a stream_id below
/// program_stream_map opens no PES packet.
#[test]
fn ac6_a_pack_header_read_as_a_pes_is_refused() -> TestResult {
    let mut program = fixture("mpeg2_gop4.mpg")?;
    // The first pack header's check bits are the top two bits of byte 4.
    *program
        .get_mut(4)
        .ok_or("the pack header is shorter than its check bits")? ^= 0x80;
    let error = demux(&program, VideoCodec::Mpeg2)
        .err()
        .ok_or("a shifted pack header was accepted")?;
    assert!(error.to_string().contains("pack header"), "{error}");

    let mut bare = fixture("mpeg2_gop4.pes")?;
    // A pack start code appended after the video packet, where the next
    // PES packet would begin. A stream_id below program_stream_map opens
    // no PES packet, so the pack header is refused as a PES rather than
    // silently swallowed.
    bare.extend_from_slice(&[0, 0, 1, 0xBA]);
    let error = demux(&bare, VideoCodec::Mpeg2)
        .err()
        .ok_or("a pack header inside a bare PES stream was accepted")?;
    assert!(error.to_string().contains("PES packet"), "{error}");
    Ok(())
}

// ---------------------------------------------------------------------------
// Codec configuration
// ---------------------------------------------------------------------------

/// RFC 6381 section 3.3: avc1 followed by the hexadecimal profile_idc,
/// constraint flags byte and level_idc, the first three bytes after the NAL
/// header of the SPS, Rec. ITU-T H.264 (08/2024) 7.3.2.1.1. The record is the
/// avcC body, read here by the box walker. 64 by 64 is `size=64x64`.
#[test]
fn h264_codec_config_from_the_mp4_record() -> TestResult {
    let input = fixture("h264_gop12.mp4")?;
    let track = reference_mp4(&input)?;
    let record = track.configuration.clone().ok_or("no avcC")?;
    let table = demux(&input, VideoCodec::H264)?;
    let config = table.codec_config();
    // The record repeats those three bytes at offsets 1 to 3.
    let expected = format!(
        "avc1.{:02X}{:02X}{:02X}",
        byte(&record, 1)?,
        byte(&record, 2)?,
        byte(&record, 3)?
    );
    assert_eq!(config.codec_string.as_deref(), Some(expected.as_str()));
    // `-profile:v high` is profile_idc 100, Rec. ITU-T H.264 (08/2024) A.2.4.
    assert!(expected.starts_with("avc1.64"), "{expected}");
    assert_eq!(config.description.as_deref(), Some(record.as_slice()));
    assert_eq!(config.sample_format, reference_length_size(&track)?);
    assert_eq!(
        config.coded_size,
        FrameSize {
            width: 64,
            height: 64
        }
    );
    assert_eq!(
        config.visible_size,
        FrameSize {
            width: 64,
            height: 64
        }
    );
    assert!(!config.has_audio);
    assert!(!config.interlaced);
    assert_eq!(
        config.colour, None,
        "no colour arguments, so no description"
    );
    Ok(())
}

/// The same string from the SPS of the Annex B stream, read by start code.
#[test]
fn h264_codec_string_from_an_annex_b_sps() -> TestResult {
    let input = fixture("h264_gop12.h264")?;
    let sps = start_code_units(&input)
        .into_iter()
        .find(|unit| unit.first().is_some_and(|header| header & 0x1F == 7))
        .ok_or("no SPS")?;
    let expected = format!(
        "avc1.{:02X}{:02X}{:02X}",
        byte(sps, 1)?,
        byte(sps, 2)?,
        byte(sps, 3)?
    );
    let table = demux(&input, VideoCodec::H264)?;
    assert_eq!(
        table.codec_config().codec_string.as_deref(),
        Some(expected.as_str())
    );
    Ok(())
}

/// The HEVC string, written from the general profile, tier and level of the
/// SPS, Rec. ITU-T H.265 (07/2024) 7.3.3, in the dotted form of ISO/IEC
/// 14496-15 Annex E as the WebCodecs HEVC registration cites it. That annex
/// was not available to read, so the form here is the commonly published one
/// and is a review item: the profile space letter and profile_idc, the 32
/// compatibility flags bit reversed in hexadecimal, L or H and the level_idc,
/// then the six constraint bytes in hexadecimal with trailing zero bytes left
/// out.
#[test]
fn hevc_codec_string_from_the_sps_profile_tier_level() -> TestResult {
    for (name, profile_idc) in [("hevc_main.mp4", 1u8), ("hevc_main10.mp4", 2u8)] {
        let input = fixture(name)?;
        let table = demux(&input, VideoCodec::H265)?;
        let track = reference_mp4(&input)?;
        let format = reference_length_size(&track)?;
        let record = track.configuration.ok_or("no hvcC")?;
        let ptl = hevc_profile_tier_level(&record)?;
        // Main is profile_idc 1 and Main 10 is 2, Rec. ITU-T H.265 (07/2024)
        // A.3.2 and A.3.3, from `-pix_fmt yuv420p` and `yuv420p10le`.
        assert_eq!(ptl.profile_idc, profile_idc, "{name}");
        assert_eq!(
            table.codec_config().codec_string.as_deref(),
            Some(ptl.codec_string().as_str()),
            "{name}"
        );
        assert_eq!(
            table.codec_config().description.as_deref(),
            Some(record.as_slice()),
            "{name}"
        );
        assert_eq!(table.codec_config().sample_format, format, "{name}");
    }
    Ok(())
}

struct ProfileTierLevel {
    profile_space: u8,
    tier: bool,
    profile_idc: u8,
    compatibility: u32,
    constraints: [u8; 6],
    level_idc: u8,
}

impl ProfileTierLevel {
    fn codec_string(&self) -> String {
        let space = match self.profile_space {
            1 => "A",
            2 => "B",
            3 => "C",
            _ => "",
        };
        let mut text = format!(
            "hvc1.{space}{}.{:X}.{}{}",
            self.profile_idc,
            self.compatibility.reverse_bits(),
            if self.tier { 'H' } else { 'L' },
            self.level_idc
        );
        let kept = self
            .constraints
            .iter()
            .rposition(|value| *value != 0)
            .map_or(0, |last| last + 1);
        for value in self.constraints.iter().take(kept) {
            text.push_str(&format!(".{value:02X}"));
        }
        text
    }
}

/// The SPS from the hvcC arrays, then the general profile_tier_level fields
/// after its two byte NAL header and the byte holding the vps id, sub-layer
/// count and nesting flag, Rec. ITU-T H.265 (07/2024) 7.3.2.2.1 and 7.3.3.
/// Emulation prevention bytes are removed first, 7.3.1.1. The arrays start
/// with numOfArrays at byte 22, and each holds a byte with NAL_unit_type in
/// its low six bits, a 16-bit count and each unit behind a 16-bit length.
/// That is the HEVCDecoderConfigurationRecord of ISO/IEC 14496-15 8.3.3.1,
/// which was not available to read, so this reader and the demuxer share one
/// unchecked transcription of it and a reviewer checks it against the text.
fn hevc_profile_tier_level(record: &[u8]) -> TestResult<ProfileTierLevel> {
    let arrays = usize::from(byte(record, 22)?);
    let mut position = 23usize;
    for _ in 0..arrays {
        let nal_type = byte(record, position)? & 0x3F;
        let count = usize::from(be16(record, position + 1)?);
        position += 3;
        for _ in 0..count {
            let length = usize::from(be16(record, position)?);
            let nal = bytes_at(record, position + 2, length)?;
            position += 2 + length;
            if nal_type != 33 {
                continue;
            }
            let mut rbsp = Vec::new();
            let mut zeros = 0usize;
            for value in nal.iter().skip(2) {
                if zeros >= 2 && *value == 3 {
                    zeros = 0;
                    continue;
                }
                zeros = if *value == 0 { zeros + 1 } else { 0 };
                rbsp.push(*value);
            }
            let first = byte(&rbsp, 1)?;
            return Ok(ProfileTierLevel {
                profile_space: first >> 6,
                tier: first & 0x20 != 0,
                profile_idc: first & 0x1F,
                compatibility: be32(&rbsp, 2)?,
                constraints: bytes_at(&rbsp, 6, 6)?.try_into()?,
                level_idc: byte(&rbsp, 12)?,
            });
        }
    }
    Err("no SPS in the hvcC arrays".into())
}

/// Item 6 of the plan, per field as the lead ruled on review pass 1, PS3.5
/// 8.2.8: the range is the stream's whenever video_signal_type_present_flag
/// is set, and the code points are the stream's colour description when it
/// has one and the colr box's otherwise. Each expected code point is the Rec.
/// ITU-T H.273 value of the name the generator gave ffmpeg, `bt470bg` 5,
/// `bt709` 1 and `smpte170m` 6, and range `pc` is a full range flag of 1. The
/// three code points of each description differ, so a reader that swaps two
/// fields fails here.
#[test]
fn colour_description_per_field_from_the_stream_then_colr() -> TestResult {
    use ColourSource::{ColrBox, SequenceDisplayExtension, Vui};
    // (clip, codec, code point source, code points, range source, full range)
    let cases = [
        (
            "h264_vui.mp4",
            VideoCodec::H264,
            Some((Vui, [5, 1, 6], Vui, false)),
        ),
        (
            "h264_vui.h264",
            VideoCodec::H264,
            Some((Vui, [5, 1, 6], Vui, false)),
        ),
        (
            "h264_vui_full.mp4",
            VideoCodec::H264,
            Some((Vui, [1, 6, 5], Vui, true)),
        ),
        (
            "h264_colr.mp4",
            VideoCodec::H264,
            Some((ColrBox, [1, 6, 5], ColrBox, false)),
        ),
        (
            "h264_colr_full.mp4",
            VideoCodec::H264,
            Some((ColrBox, [1, 6, 5], ColrBox, true)),
        ),
        // The stream says 5, 1, 6 and the colr box says 1, 6, 5.
        (
            "h264_vui_and_colr.mp4",
            VideoCodec::H264,
            Some((Vui, [5, 1, 6], Vui, false)),
        ),
        ("h264_plain.mp4", VideoCodec::H264, None),
        (
            "hevc_main.mp4",
            VideoCodec::H265,
            Some((Vui, [5, 1, 6], Vui, false)),
        ),
        (
            "hevc_main.h265",
            VideoCodec::H265,
            Some((Vui, [5, 1, 6], Vui, false)),
        ),
        // The review's clip: the VUI signals range 0 and no code points, and
        // the colr box says 1, 6, 5 and full range. The code points come from
        // colr and the range stays the stream's, so MP4 and the bare stream
        // agree on it. The bare stream's code points are E.3.1's inferred 2.
        (
            "hevc_main10_colr_full.mp4",
            VideoCodec::H265,
            Some((ColrBox, [1, 6, 5], Vui, false)),
        ),
        (
            "hevc_main10.h265",
            VideoCodec::H265,
            Some((Vui, [2, 2, 2], Vui, false)),
        ),
        (
            "mpeg2_gop4.m2v",
            VideoCodec::Mpeg2,
            Some((
                SequenceDisplayExtension,
                [5, 1, 6],
                SequenceDisplayExtension,
                false,
            )),
        ),
        (
            "mpeg2_gop4.mp4",
            VideoCodec::Mpeg2,
            Some((
                SequenceDisplayExtension,
                [5, 1, 6],
                SequenceDisplayExtension,
                false,
            )),
        ),
        (
            "mpeg2_gop4.mpg",
            VideoCodec::Mpeg2,
            Some((
                SequenceDisplayExtension,
                [5, 1, 6],
                SequenceDisplayExtension,
                false,
            )),
        ),
        (
            "mpeg2_gop4.pes",
            VideoCodec::Mpeg2,
            Some((
                SequenceDisplayExtension,
                [5, 1, 6],
                SequenceDisplayExtension,
                false,
            )),
        ),
    ];
    for (name, codec, expected) in cases {
        let table = demux(&fixture(name)?, codec)?;
        let expected = expected.map(
            |(code_point_source, [primaries, transfer, matrix], range_source, full_range)| {
                ColourDescription {
                    code_point_source,
                    range_source,
                    colour_primaries: primaries,
                    transfer_characteristics: transfer,
                    matrix_coefficients: matrix,
                    full_range,
                }
            },
        );
        assert_eq!(table.codec_config().colour, expected, "{name}");
    }
    Ok(())
}

/// Cropping. Rec. ITU-T H.264 (08/2024) 7-13 to 7-18 code whole 16 by 16
/// macroblocks, so a 56 by 56 picture is coded 64 by 64 and cropped by 7-19
/// to 7-24 in both directions. Rec. ITU-T H.262 (02/2000) 6.3.3 gives mb_width
/// as ( horizontal_size + 15 ) / 16 and, for a progressive sequence, mb_height
/// as ( vertical_size + 15 ) / 16. Rec. ITU-T H.265 (07/2024) leaves the coded
/// size to the encoder, so only the visible size, the generator's
/// `size=60x60`, is checked there.
#[test]
fn cropping_gives_the_visible_size() -> TestResult {
    let square = |side| FrameSize {
        width: side,
        height: side,
    };
    let h264 = demux(&fixture("h264_crop.mp4")?, VideoCodec::H264)?;
    assert_eq!(h264.codec_config().visible_size, square(56));
    assert_eq!(h264.codec_config().coded_size, square(64));
    let mpeg2 = demux(&fixture("mpeg2_crop.m2v")?, VideoCodec::Mpeg2)?;
    assert_eq!(mpeg2.codec_config().visible_size, square(56));
    assert_eq!(mpeg2.codec_config().coded_size, square(64));
    let hevc = demux(&fixture("hevc_crop.mp4")?, VideoCodec::H265)?;
    assert_eq!(hevc.codec_config().visible_size, square(60));
    Ok(())
}

/// A movie extends box only announces that fragments may follow. With no
/// movie fragment box the samples are all in the sample tables, so adding an
/// empty `mvex` to `h264_plain.mp4`'s moov, its last box, changes no sample.
#[test]
fn a_movie_extends_box_without_fragments_is_read() -> TestResult {
    let input = fixture("h264_plain.mp4")?;
    let top = boxes(&input, 0, input.len())?;
    let moov = *top.last().ok_or("no boxes")?;
    assert_eq!(&moov.kind, b"moov");
    assert_eq!(moov.end, input.len());
    let mut extended = input.clone();
    extended.extend_from_slice(&[0, 0, 0, 8]);
    extended.extend_from_slice(b"mvex");
    let size = u32::try_from(moov.end - (moov.body - 8) + 8)?;
    let header = moov.body - 8;
    for (offset, value) in size.to_be_bytes().iter().enumerate() {
        if let Some(slot) = extended.get_mut(header + offset) {
            *slot = *value;
        }
    }
    let original = demux(&input, VideoCodec::H264)?;
    assert_eq!(
        demux(&extended, VideoCodec::H264)?.samples(),
        original.samples()
    );
    Ok(())
}

/// `interlaced=1:tff=1` codes with frame_mbs_only_flag 0, Rec. ITU-T H.264
/// (08/2024) 7.4.2.1.1. Every other H.264 clip is progressive.
#[test]
fn interlace_is_named() -> TestResult {
    let table = demux(&fixture("h264_interlaced.mp4")?, VideoCodec::H264)?;
    assert!(table.codec_config().interlaced);
    assert_eq!(table.samples().len(), 4);
    let table = demux(&fixture("h264_plain.mp4")?, VideoCodec::H264)?;
    assert!(!table.codec_config().interlaced);
    Ok(())
}

/// MPEG-2 has no WebCodecs registration, so there is no codec string, and the
/// sequence header carries the size, Rec. ITU-T H.262 (02/2000) 6.2.2.1.
#[test]
fn mpeg2_codec_config() -> TestResult {
    for name in [
        "mpeg2_gop4.mp4",
        "mpeg2_gop4.m2t",
        "mpeg2_gop4.m2v",
        "mpeg2_gop4.mpg",
        "mpeg2_gop4.pes",
    ] {
        let table = demux(&fixture(name)?, VideoCodec::Mpeg2)?;
        let config = table.codec_config();
        assert_eq!(config.codec_string, None, "{name}");
        assert_eq!(config.description, None, "{name}");
        assert_eq!(
            config.visible_size,
            FrameSize {
                width: 64,
                height: 64
            },
            "{name}"
        );
        assert_eq!(
            config.coded_size,
            FrameSize {
                width: 64,
                height: 64
            },
            "{name}"
        );
        assert!(!config.interlaced, "{name}");
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Refusals
// ---------------------------------------------------------------------------

#[test]
fn an_unknown_container_is_refused_by_name() -> TestResult {
    let input = fixture("garbage.bin")?;
    for codec in [VideoCodec::H264, VideoCodec::H265, VideoCodec::Mpeg2] {
        assert_eq!(
            demux(&input, codec).err(),
            Some(VideoError::UnknownContainer)
        );
    }
    assert_eq!(
        demux(&[], VideoCodec::H264).err(),
        Some(VideoError::UnknownContainer)
    );
    Ok(())
}

#[test]
fn a_fragmented_mp4_is_refused_by_name() -> TestResult {
    let error = demux(&fixture("h264_fragmented.mp4")?, VideoCodec::H264)
        .err()
        .ok_or("fragmented MP4 accepted")?;
    assert!(matches!(error, VideoError::Unsupported { .. }), "{error:?}");
    assert!(error.to_string().contains("fragmented"), "{error}");
    Ok(())
}

/// The transfer syntax names the codec and the container names it again. A
/// disagreement is refused with both named, rather than handing the wrong
/// codec's samples to a decoder.
#[test]
fn a_codec_that_disagrees_with_the_transfer_syntax_is_refused() -> TestResult {
    let cases = [
        ("h264_gop12.mp4", VideoCodec::H265, VideoCodec::H264),
        ("hevc_main.m2t", VideoCodec::H264, VideoCodec::H265),
        ("mpeg2_gop4.mp4", VideoCodec::H264, VideoCodec::Mpeg2),
        ("mpeg2_gop4.m2v", VideoCodec::H264, VideoCodec::Mpeg2),
        ("h264_gop12.m2t", VideoCodec::Mpeg2, VideoCodec::H264),
    ];
    for (name, expected, found) in cases {
        let error = demux(&fixture(name)?, expected)
            .err()
            .ok_or("mismatch accepted")?;
        assert_eq!(
            error,
            VideoError::CodecMismatch { expected, found },
            "{name}"
        );
    }
    Ok(())
}

/// A truncated or damaged file returns an error or a shorter table and never
/// panics, because a panic poisons the wasm instance, HLD section 23. This
/// sweep covers only what it generates: about 61 truncations and 61 one-byte
/// corruptions of each clip listed, each read as all three codecs. It is not
/// evidence about crafted fields, which is why the range checks of each
/// parser have their own tests, `delta_scale_outside_its_range_is_refused`
/// among them.
#[test]
fn damaged_input_never_panics() -> TestResult {
    let names = [
        "h264_gop12.mp4",
        "h264_gop12.m2t",
        "h264_gop12.h264",
        "hevc_main.mp4",
        "hevc_main.h265",
        "mpeg2_gop4.m2v",
        "mpeg2_gop4.m2t",
        "mpeg2_gop4.mpg",
        "mpeg2_gop4.pes",
    ];
    for name in names {
        let input = fixture(name)?;
        let step = (input.len() / 61).max(1);
        for cut in (0..input.len()).step_by(step) {
            let prefix = input.get(..cut).ok_or("cut out of range")?;
            let _ = demux(prefix, VideoCodec::H264);
            let _ = demux(prefix, VideoCodec::H265);
            let _ = demux(prefix, VideoCodec::Mpeg2);
            let mut flipped = input.clone();
            if let Some(value) = flipped.get_mut(cut) {
                *value ^= 0xA5;
            }
            let _ = demux(&flipped, VideoCodec::H264);
            let _ = demux(&flipped, VideoCodec::H265);
            let _ = demux(&flipped, VideoCodec::Mpeg2);
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Crafted MP4 files, the lead rulings on review pass 1. A small box tree
// rewriter, written from the same "Atoms" layout as the reader above, edits a
// clip whose moov box is its last box, so no chunk offset into mdat moves.
// ---------------------------------------------------------------------------

/// A box, either raw bytes or a container with a fixed prefix before its
/// children: none for moov, trak, mdia, minf and stbl, the version, flags and
/// entry count for stsd, and the 78 fixed bytes of a visual sample entry.
#[derive(Clone, Debug)]
enum Node {
    Leaf([u8; 4], Vec<u8>),
    Container([u8; 4], Vec<u8>, Vec<Node>),
}

fn prefix_length(kind: &[u8; 4]) -> Option<usize> {
    match kind {
        b"moov" | b"trak" | b"mdia" | b"minf" | b"stbl" => Some(0),
        b"stsd" => Some(8),
        b"avc1" | b"avc3" | b"hvc1" | b"hev1" | b"mp4v" => Some(78),
        _ => None,
    }
}

fn parse_nodes(bytes: &[u8], start: usize, end: usize) -> TestResult<Vec<Node>> {
    let mut nodes = Vec::new();
    for found in boxes(bytes, start, end)? {
        let body = bytes_at(bytes, found.body, found.end - found.body)?;
        nodes.push(match prefix_length(&found.kind) {
            Some(prefix) => Node::Container(
                found.kind,
                bytes_at(body, 0, prefix)?.to_vec(),
                parse_nodes(bytes, found.body + prefix, found.end)?,
            ),
            None => Node::Leaf(found.kind, body.to_vec()),
        });
    }
    Ok(nodes)
}

fn serialise(nodes: &[Node]) -> TestResult<Vec<u8>> {
    let mut out = Vec::new();
    for node in nodes {
        let (kind, body) = match node {
            Node::Leaf(kind, body) => (kind, body.clone()),
            Node::Container(kind, prefix, children) => {
                (kind, [prefix.clone(), serialise(children)?].concat())
            }
        };
        out.extend_from_slice(&u32::try_from(body.len() + 8)?.to_be_bytes());
        out.extend_from_slice(kind);
        out.extend_from_slice(&body);
    }
    Ok(out)
}

/// Applies `edit` to the first leaf of type `kind`, depth first, and lets it
/// return boxes to insert after that leaf.
fn edit_leaf(
    nodes: &mut Vec<Node>,
    kind: &[u8; 4],
    edit: &mut dyn FnMut(&mut Vec<u8>) -> Vec<Node>,
) -> bool {
    for position in 0..nodes.len() {
        let inserted = match nodes.get_mut(position) {
            Some(Node::Leaf(found, body)) if found == kind => Some(edit(body)),
            Some(Node::Container(_, _, children)) => {
                if edit_leaf(children, kind, edit) {
                    return true;
                }
                None
            }
            _ => None,
        };
        if let Some(inserted) = inserted {
            for (offset, node) in inserted.into_iter().enumerate() {
                nodes.insert(position + 1 + offset, node);
            }
            return true;
        }
    }
    false
}

/// `name` with the first `kind` box edited, the moov box rebuilt with sizes
/// that agree, and every byte before the moov box unchanged.
fn rewritten(
    name: &str,
    kind: &[u8; 4],
    mut edit: impl FnMut(&mut Vec<u8>) -> Vec<Node>,
) -> TestResult<Vec<u8>> {
    let input = fixture(name)?;
    let top = boxes(&input, 0, input.len())?;
    let moov = *top.last().ok_or("no boxes")?;
    if &moov.kind != b"moov" || moov.end != input.len() {
        return Err("the moov box is not last".into());
    }
    let mut nodes = parse_nodes(&input, moov.body - 8, moov.end)?;
    if !edit_leaf(&mut nodes, kind, &mut edit) {
        return Err(format!("no {kind:?} box").into());
    }
    let prefix = bytes_at(&input, 0, moov.body - 8)?;
    Ok([prefix.to_vec(), serialise(&nodes)?].concat())
}

fn add_to_be32(body: &mut [u8], at: usize, step: u32) {
    let value = body
        .get(at..at + 4)
        .and_then(|field| <[u8; 4]>::try_from(field).ok())
        .map(u32::from_be_bytes)
        .unwrap_or_default();
    for (offset, byte) in (value + step).to_be_bytes().iter().enumerate() {
        if let Some(slot) = body.get_mut(at + offset) {
            *slot = *byte;
        }
    }
}

/// The rewriter changes nothing it is not asked to: an edit that leaves the
/// box alone reproduces the clip byte for byte, so the cases below differ from
/// their clip only by their edit.
#[test]
fn the_box_rewriter_is_exact() -> TestResult {
    for name in ["h264_gop12.mp4", "h264_colr.mp4"] {
        assert_eq!(
            rewritten(name, b"stss", |_| Vec::new())?,
            fixture(name)?,
            "{name}"
        );
    }
    Ok(())
}

/// Review pass 1 D2: an `stss` entry count one too large, with a `free` box
/// after it whose bytes would read as a sixth sync sample number. The count
/// runs past the box, so the table is refused rather than given a random
/// access point that is not one.
#[test]
fn a_sync_sample_count_past_its_box_is_refused() -> TestResult {
    let input = rewritten("h264_gop12.mp4", b"stss", |body| {
        add_to_be32(body, 4, 1);
        vec![Node::Leaf(*b"free", vec![0; 48])]
    })?;
    assert_eq!(
        demux(&input, VideoCodec::H264).err(),
        Some(VideoError::Truncated {
            structure: "MP4 sync sample box"
        })
    );
    Ok(())
}

/// The same for an `stsc` entry count one too large.
#[test]
fn a_sample_to_chunk_count_past_its_box_is_refused() -> TestResult {
    let input = rewritten("h264_gop12.mp4", b"stsc", |body| {
        add_to_be32(body, 4, 1);
        Vec::new()
    })?;
    assert_eq!(
        demux(&input, VideoCodec::H264).err(),
        Some(VideoError::Truncated {
            structure: "MP4 sample-to-chunk box"
        })
    );
    Ok(())
}

/// A constant sample size of one byte is backed by `count * 1` bytes of file
/// alone, so a 100 MB file would let `sample_table` size its table from a
/// count of a hundred million records at about 56 bytes each. The allocation
/// bound refuses a count past 2^21 by name before anything is allocated, and
/// the `free` box's filler keeps the file longer than the count, so the
/// refusal is the bound's and not a truncation's.
#[test]
fn a_constant_sample_size_past_the_table_bound_is_refused() -> TestResult {
    // MAX_TABLE_SAMPLES is 2^21, so one past it refuses. The literal, because
    // the constant is private to the demuxer and the test is its red light.
    let count: u32 = 2_097_153;
    let filler = usize::try_from(count)? + 1024 - fixture("h264_gop12.mp4")?.len();
    let input = rewritten("h264_gop12.mp4", b"stsz", |body| {
        // Version and flags stay, then the 32-bit constant size 1 and the
        // count past the bound replace the rest of the body.
        let flags = body.get(..4).map(<[u8]>::to_vec).unwrap_or_default();
        *body = [
            flags,
            1_u32.to_be_bytes().to_vec(),
            count.to_be_bytes().to_vec(),
        ]
        .concat();
        vec![Node::Leaf(*b"free", vec![0; filler])]
    })?;
    assert_eq!(
        demux(&input, VideoCodec::H264).err(),
        Some(VideoError::SampleTableTooLarge)
    );
    Ok(())
}

/// A body cut short ends inside the field the reader needs, and each read
/// stops at its own box, so the box is named as ending early. hdlr needs 12
/// bytes for its handler type, version 0 mdhd 16 for its time scale, colr 11
/// for an nclx full range flag, and stss and stsc one whole entry more than
/// they keep.
#[test]
fn a_box_cut_short_is_refused_by_name() -> TestResult {
    let cases: [(&str, &[u8; 4], usize, &str); 5] = [
        ("h264_gop12.mp4", b"hdlr", 8, "MP4 handler box"),
        ("h264_gop12.mp4", b"mdhd", 12, "MP4 media header"),
        ("h264_colr.mp4", b"colr", 10, "colr box"),
        ("h264_gop12.mp4", b"stss", 4, "MP4 sync sample box"),
        ("h264_gop12.mp4", b"stsc", 4, "MP4 sample-to-chunk box"),
    ];
    for (name, kind, cut, structure) in cases {
        let input = rewritten(name, kind, |body| {
            // hdlr, mdhd and colr keep `cut` bytes, stss and stsc lose `cut`.
            let keep = if matches!(kind, b"stss" | b"stsc") {
                body.len() - cut
            } else {
                cut
            };
            body.truncate(keep);
            Vec::new()
        })?;
        assert_eq!(
            demux(&input, VideoCodec::H264).err(),
            Some(VideoError::Truncated { structure }),
            "{kind:?}"
        );
    }
    Ok(())
}

/// ISO/IEC 14496-12 mdhd version 1 widens creation, modification and
/// duration to 64 bits and keeps the 32-bit time scale after the two times.
/// That layout was not available to read and is a review item. A clip's mdhd
/// rewritten to version 1 with the same values gives the same table.
#[test]
fn a_version_1_media_header_gives_the_same_table() -> TestResult {
    let input = rewritten("h264_gop12.mp4", b"mdhd", |body| {
        let field = |at: usize| body.get(at..at + 4).map(<[u8]>::to_vec).unwrap_or_default();
        let widen = |at: usize| [vec![0; 4], field(at)].concat();
        let rest = body.get(20..).map(<[u8]>::to_vec).unwrap_or_default();
        let flags = body.get(1..4).map(<[u8]>::to_vec).unwrap_or_default();
        *body = [
            vec![1],
            flags,
            widen(4),
            widen(8),
            field(12),
            widen(16),
            rest,
        ]
        .concat();
        Vec::new()
    })?;
    let original = demux(&fixture("h264_gop12.mp4")?, VideoCodec::H264)?;
    let table = demux(&input, VideoCodec::H264)?;
    assert_eq!(table.timescale(), original.timescale());
    assert_eq!(table.samples(), original.samples());
    Ok(())
}

/// Review pass 1 D1 through the public path: the generator's two Annex B
/// SPS clips carry delta_scale 2^31 - 1 and -(2^31 - 1), outside 7.4.2.1.1.1's
/// -128 to +127, and are refused by name.
#[test]
fn delta_scale_outside_its_range_is_refused() -> TestResult {
    for name in ["h264_delta_scale_high.h264", "h264_delta_scale_low.h264"] {
        assert_eq!(
            demux(&fixture(name)?, VideoCodec::H264).err(),
            Some(VideoError::Malformed {
                structure: "H.264 sequence parameter set",
                reason: "delta_scale outside -128 to 127",
            }),
            "{name}"
        );
    }
    Ok(())
}

/// Rec. ITU-T H.222.0 (08/2023) 2.4.3.3: a continuity_counter jump is allowed
/// where discontinuity_indicator is set, Table 2-6. From the first video
/// packet carrying an adaptation field with flags, every video
/// continuity_counter is raised by 5 modulo 16 and that packet's
/// discontinuity_indicator set, and the table is the clip's own.
#[test]
fn a_flagged_continuity_jump_is_accepted() -> TestResult {
    let input = fixture("h264_gop12.m2t")?;
    let pid = video_pid(&input)?;
    let mut jumped = input.clone();
    let mut found = false;
    let mut seen_video = false;
    let mut jump_at = 0usize;
    for (number, (packet_pid, packet)) in ts_packets(&input)?.into_iter().enumerate() {
        if packet_pid != pid {
            continue;
        }
        let at = number * 188;
        let control = byte(packet, 3)?;
        // The jump needs a video packet before it to jump from.
        let flagged = seen_video && control & 0x20 != 0 && byte(packet, 4)? > 0;
        seen_video = true;
        if !found && !flagged {
            continue;
        }
        if !found {
            jump_at = at;
        }
        if !found {
            found = true;
            if let Some(flags) = jumped.get_mut(at + 5) {
                *flags |= 0x80;
            }
        }
        if let Some(slot) = jumped.get_mut(at + 3) {
            *slot = (control & 0xF0) | (((control & 0x0F) + 5) % 16);
        }
    }
    assert!(
        found,
        "the clip has a video packet with adaptation field flags"
    );
    let original = demux(&input, VideoCodec::H264)?;
    assert_eq!(
        demux(&jumped, VideoCodec::H264)?.samples(),
        original.samples()
    );
    // Without the indicator the same jump is a missing packet.
    let mut unflagged = jumped.clone();
    if let Some(flags) = unflagged.get_mut(jump_at + 5) {
        *flags &= 0x7F;
    }
    let error = demux(&unflagged, VideoCodec::H264)
        .err()
        .ok_or("an unflagged jump was accepted")?;
    assert!(error.to_string().contains("continuity_counter"), "{error}");
    Ok(())
}

/// Rec. ITU-T H.265 (07/2024) 7.4.2.4.4 NOTE 1: the last VCL NAL unit before
/// a picture may have nuh_layer_id above 0. Built from `hevc_main.h265`: the
/// first picture's units, a copy of its slice with nuh_layer_id 1, the PPS
/// again, then the second picture's slice. The PPS follows a VCL NAL unit, so
/// it opens the second access unit, and the layer 1 slice stays in the first.
#[test]
fn a_layer_1_slice_stays_in_its_access_unit() -> TestResult {
    let input = fixture("hevc_main.h265")?;
    let units = start_code_units(&input);
    let kind = |unit: &&[u8]| unit.first().map(|header| (header >> 1) & 0x3F);
    let first_vcl = units
        .iter()
        .position(|unit| kind(unit).is_some_and(|k| k <= 31))
        .ok_or("no slice")?;
    let second_vcl = units
        .iter()
        .skip(first_vcl + 1)
        .position(|unit| kind(unit).is_some_and(|k| k <= 31))
        .ok_or("no second slice")?
        + first_vcl
        + 1;
    let pps = units
        .iter()
        .find(|unit| kind(unit) == Some(34))
        .ok_or("no PPS")?;
    let slice = units.get(first_vcl).ok_or("no slice")?;
    // 7.3.1.2: nuh_layer_id is the low bit of byte 0 and the top five bits of
    // byte 1, so layer 1 is 0b00001 in byte 1's top bits.
    let mut layered = slice.to_vec();
    if let Some(second) = layered.get_mut(1) {
        *second = (1 << 3) | (*second & 0x07);
    }
    let mut chosen: Vec<Vec<u8>> = units
        .iter()
        .take(first_vcl + 1)
        .map(|unit| unit.to_vec())
        .collect();
    chosen.push(layered);
    chosen.push(pps.to_vec());
    chosen.push(units.get(second_vcl).ok_or("no second slice")?.to_vec());
    let stream: Vec<u8> = chosen
        .iter()
        .flat_map(|unit| [0u8, 0, 0, 1].into_iter().chain(unit.iter().copied()))
        .collect();
    let pps_start: usize = chosen
        .iter()
        .take(first_vcl + 2)
        .map(|unit| unit.len() + 4)
        .sum();
    let table = demux(&stream, VideoCodec::H265)?;
    let mut starts: Vec<(usize, usize)> = table
        .samples()
        .iter()
        .map(|sample| (sample.decode_index, sample.range.start))
        .collect();
    starts.sort_unstable();
    assert_eq!(starts, [(0, 0), (1, pps_start)]);
    Ok(())
}

/// Annex A's CRC_32: polynomial 0x04C11DB7, registers starting at 1, bits
/// most significant first, over the section up to its CRC_32 field.
fn crc32_mpeg(bytes: &[u8]) -> u32 {
    let mut register = u32::MAX;
    for byte in bytes {
        register ^= u32::from(*byte) << 24;
        for _ in 0..8 {
            register = if register & 0x8000_0000 != 0 {
                (register << 1) ^ 0x04C1_1DB7
            } else {
                register << 1
            };
        }
    }
    register
}

/// Rec. ITU-T H.222.0 (08/2023) 2.4.4.6: a PAT with current_next_indicator 0
/// is not yet applicable. With the indicator cleared in every PAT of the clip,
/// and each CRC_32 recomputed, no program is ever current, so there is no
/// video stream to read. In each PAT packet, with no adaptation field and a
/// pointer_field of 0, the indicator is the low bit of section byte 5, at
/// packet byte 4 + 1 + 5, and the 13-byte section's CRC_32 ends at byte 21.
#[test]
fn a_table_not_yet_current_is_ignored() -> TestResult {
    let mut input = fixture("h264_gop12.m2t")?;
    let pats: Vec<usize> = ts_packets(&input)?
        .iter()
        .enumerate()
        .filter(|(_, (pid, _))| *pid == 0)
        .map(|(number, _)| number * 188)
        .collect();
    assert!(!pats.is_empty());
    for at in pats {
        assert_eq!(byte(&input, at + 3)? & 0x30, 0x10, "payload only");
        assert_eq!(byte(&input, at + 4)?, 0, "pointer_field 0");
        let length = usize::from(be16(&input, at + 6)? & 0x0FFF);
        assert_eq!(length, 13, "one program");
        if let Some(flags) = input.get_mut(at + 10) {
            *flags &= 0xFE;
        }
        let crc = crc32_mpeg(bytes_at(&input, at + 5, 3 + length - 4)?);
        for (offset, value) in crc.to_be_bytes().iter().enumerate() {
            if let Some(slot) = input.get_mut(at + 5 + 3 + length - 4 + offset) {
                *slot = *value;
            }
        }
    }
    assert_eq!(
        demux(&input, VideoCodec::H264).err(),
        Some(VideoError::NoVideoStream)
    );
    Ok(())
}

/// Review pass 2 D1, Rec. ITU-T H.264 (08/2024) 7.4.1.2.1: a PPS may arrive
/// before the SPS it names, because each is required only before its
/// activation. `h264_gop12_pps_first.h264` is `h264_gop12.h264` with its first
/// SPS and PPS exchanged, and gives the AC3 table.
#[test]
fn a_pps_before_its_sps_gives_the_mp4_table() -> TestResult {
    let reference = fixture("h264_gop12.mp4")?;
    let input = fixture("h264_gop12_pps_first.h264")?;
    let table = assert_same_table(&reference, &input, VideoCodec::H264, VideoContainer::AnnexB)?;
    assert_eq!(table.samples().len(), 60);
    Ok(())
}

/// Review pass 2 S1: x264 High 10 at QP 1 writes pic_init_qp_minus26 -37,
/// below the -26 an 8-bit SPS allows and inside the -38 that 7.4.2.2 gives a
/// 10-bit one. A real encoder's stream crosses the bit-depth-dependent bound
/// and is accepted, as Annex B and against its own MP4 table.
#[test]
fn a_10_bit_low_qp_stream_is_accepted() -> TestResult {
    let reference = fixture("h264_high10_qp1.mp4")?;
    let input = fixture("h264_high10_qp1.h264")?;
    let table = assert_same_table(&reference, &input, VideoCodec::H264, VideoContainer::AnnexB)?;
    assert_eq!(table.samples().len(), 4);
    assert!(
        table
            .codec_config()
            .codec_string
            .as_deref()
            .is_some_and(|text| text.starts_with("avc1.6E"))
    );
    Ok(())
}

/// A visual sample entry is 78 fixed bytes before its child boxes, QuickTime
/// File Format "Video sample description". An avc1 entry cut to 40 bytes is
/// refused as ending early, not as missing its avcC box.
#[test]
fn a_visual_sample_entry_cut_short_is_refused() -> TestResult {
    let input = fixture("h264_gop12.mp4")?;
    let top = boxes(&input, 0, input.len())?;
    let moov = *top.last().ok_or("no boxes")?;
    let mut nodes = parse_nodes(&input, moov.body - 8, moov.end)?;
    assert!(cut_container(&mut nodes, b"avc1", 40), "an avc1 entry");
    let prefix = bytes_at(&input, 0, moov.body - 8)?;
    let cut = [prefix.to_vec(), serialise(&nodes)?].concat();
    assert_eq!(
        demux(&cut, VideoCodec::H264).err(),
        Some(VideoError::Truncated {
            structure: "MP4 visual sample entry"
        })
    );
    Ok(())
}

/// Replaces the first container box of type `kind` with a leaf holding its
/// first `keep` body bytes.
fn cut_container(nodes: &mut [Node], kind: &[u8; 4], keep: usize) -> bool {
    for node in nodes.iter_mut() {
        if let Node::Container(found, prefix, children) = node {
            if found == kind {
                let body = [prefix.clone(), serialise(children).unwrap_or_default()].concat();
                *node = Node::Leaf(*kind, body.into_iter().take(keep).collect());
                return true;
            }
            if cut_container(children, kind, keep) {
                return true;
            }
        }
    }
    false
}
