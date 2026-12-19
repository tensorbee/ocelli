//! The MP4 sample table.
//!
//! The first implementation followed Apple's QuickTime File Format and its
//! sample table atoms. The subsequent ISO/IEC 14496-12:2012 review checked
//! the media header, sample table layout, timing and colour information.
//! The avcC and hvcC records of ISO/IEC 14496-15 and the esds descriptors of
//! ISO/IEC 14496-1 are marked where they are read.

use std::ops::Range;

use super::{
    CodecConfig, ColourDescription, ColourSource, SampleFormat, SampleTable, VideoCodec,
    VideoContainer, VideoError,
    bits::{be, be_u8, be_u16, be_u32, be_u64, to_usize},
    first_vcl_nal, h264, h265, leading_parameter_sets, mpeg2, sample_head,
    table::{Decoded, MAX_SAMPLES, MAX_TABLE_SAMPLES, StreamInfo, presentation_order},
};

/// The fixed fields of a visual sample entry before its child boxes: six
/// reserved bytes and a 16-bit data reference index, then 70 bytes of image
/// description, QuickTime File Format "Video sample description".
const VISUAL_SAMPLE_ENTRY: usize = 78;
/// Version and flags of a full box.
const FULL_BOX: usize = 4;

/// One box: its type and the range of its body.
#[derive(Debug, Clone, Copy)]
struct Mp4Box {
    kind: [u8; 4],
    body: usize,
    end: usize,
}

impl Mp4Box {
    fn range(&self) -> Range<usize> {
        self.body..self.end
    }

    /// The box's own body. Every field is read from this slice, so a count
    /// that runs past the box end is `Truncated` rather than a read of the
    /// next box. `children` checked the range against the file.
    fn bytes<'a>(&self, data: &'a [u8]) -> &'a [u8] {
        data.get(self.range()).unwrap_or_default()
    }
}

/// The boxes inside `range`, "Atoms": a 32-bit size counting the header and
/// a type, a size of 1 meaning a 64-bit size follows the type, and a size of
/// 0 meaning the box runs to the end of its parent. A `uuid` box carries a
/// 16-byte extended type after that.
///
/// PS3.5 A.4 requires even-length items and lets the last fragment be
/// padded, but it does not give the pad value for an MPEG-2 stream. This
/// decoder's reading, which `top_level` admits: the stream of an
/// odd-length video carries exactly one trailing zero byte after its last
/// complete box, so the byte after the last box of the whole stream is
/// that pad and the top-level call ends its walk there. A nested list
/// that runs one zero byte past its last child is a truncated child
/// instead, and any other remainder too short for a box header is a
/// truncated one everywhere.
fn children(data: &[u8], range: Range<usize>, top_level: bool) -> Result<Vec<Mp4Box>, VideoError> {
    let mut found = Vec::new();
    let mut position = range.start;
    while position < range.end {
        if top_level && range.end - position == 1 && data.get(position) == Some(&0) {
            break;
        }
        let size32 = be_u32(data, position, "MP4 box header")?;
        let kind = be::<4>(data, position + 4, "MP4 box header")?;
        let (mut header, size) = match size32 {
            0 => (8, range.end - position),
            1 => {
                let size = be_u64(data, position + 8, "MP4 box header")?;
                (16, usize::try_from(size).map_err(|_| truncated("MP4 box"))?)
            }
            other => (8, to_usize(other, "MP4 box header")?),
        };
        if &kind == b"uuid" {
            header += 16;
        }
        let end = position
            .checked_add(size)
            .ok_or_else(|| truncated("MP4 box"))?;
        if size < header || end > range.end {
            return Err(truncated("MP4 box"));
        }
        found.push(Mp4Box {
            kind,
            body: position + header,
            end,
        });
        position = end;
    }
    Ok(found)
}

fn truncated(structure: &'static str) -> VideoError {
    VideoError::Truncated { structure }
}

fn malformed(structure: &'static str, reason: &'static str) -> VideoError {
    VideoError::Malformed { structure, reason }
}

fn find(data: &[u8], parent: &Mp4Box, kind: &[u8; 4]) -> Result<Option<Mp4Box>, VideoError> {
    Ok(children(data, parent.range(), false)?
        .into_iter()
        .find(|candidate| &candidate.kind == kind))
}

fn require(
    data: &[u8],
    parent: &Mp4Box,
    kind: &[u8; 4],
    structure: &'static str,
) -> Result<Mp4Box, VideoError> {
    find(data, parent, kind)?.ok_or_else(|| malformed(structure, "a required box is missing"))
}

/// The track handler type, "Handler reference atom": version and flags,
/// then a 32-bit component type and the 32-bit subtype that names the media.
fn handler(data: &[u8], trak: &Mp4Box) -> Result<[u8; 4], VideoError> {
    let mdia = require(data, trak, b"mdia", "MP4 track")?;
    let hdlr = require(data, &mdia, b"hdlr", "MP4 track")?;
    be::<4>(hdlr.bytes(data), FULL_BOX + 4, "MP4 handler box")
}

/// Marks the samples whose IDR slice header carries
/// `no_output_of_prior_pics_flag` 1, R11, from the avcC record's own
/// parameter sets with every sample's in-band ones joined, R19. The MP4
/// path reads each start sample's slice header against those parameter
/// sets here, so a header that does not parse against them leaves its
/// sample unmarked and the backstop covers what the plan does not know.
fn mark_discarding_idrs(
    data: &[u8],
    record: Option<Range<usize>>,
    sample_format: SampleFormat,
    decoded: &mut [Decoded],
) {
    let mut sps_table = vec![None; h264::SPS_IDS];
    let mut pps_table = vec![None; h264::PPS_IDS];
    // The avcC record's own parameter sets seed the tables. An avc3
    // entry, ISO/IEC 14496-15 5.4.1, the clause the WebCodecs AVC
    // registration of June 2026 names for the avc1 and avc3 codec strings,
    // not available to read, carries its parameter sets in the samples, so
    // its record may have no arrays at all and the samples' own are all
    // there is.
    if let Some(record) = record.and_then(|range| data.get(range)) {
        // A malformed later entry preserves the valid prefix already seeded.
        // The walk still considers the samples' own sets, S2.
        let _ = seed_avcc_record(record, &mut sps_table, &mut pps_table);
    }
    for sample in decoded {
        let Some(bytes) = data.get(sample.range.clone()) else {
            continue;
        };
        // R19: the parameter sets before the first VCL unit of every
        // sample in decode order activate as a decode of the stream does,
        // S3, matching the Annex B walks.
        for nal in leading_parameter_sets(bytes, VideoCodec::H264, sample_format) {
            match nal.first().copied().unwrap_or(0) & 0x1F {
                7 => {
                    if let Ok((id, sps)) = h264::parse_sps(nal)
                        && let Some(slot) = sps_table.get_mut(id)
                    {
                        *slot = Some(sps);
                    }
                }
                8 => {
                    if let Ok((id, pps)) = h264::parse_pps(nal)
                        && let Some(slot) = pps_table.get_mut(id)
                    {
                        *slot = Some(pps);
                    }
                }
                _ => {}
            }
        }
        if !sample.starts_decode {
            continue;
        }
        if let Some(nal) = first_vcl_nal(bytes, VideoCodec::H264, sample_format)
            && let Ok(slice) = h264::parse_slice(nal, &sps_table, &pps_table)
        {
            sample.no_output_of_prior_pics = slice.idr && slice.no_output_of_prior_pics;
        }
    }
}

/// Seeds every SPS and PPS from the avcC record's length-prefixed arrays.
/// An error stops seeding, and the caller still considers in-band sets, S2.
fn seed_avcc_record(
    record: &[u8],
    sps_table: &mut [Option<h264::Sps>],
    pps_table: &mut [Option<h264::Pps>],
) -> Result<(), VideoError> {
    visit_avcc(record, |kind, unit| {
        if kind == 7 {
            let (id, sps) = h264::parse_sps(unit)?;
            if let Some(slot) = sps_table.get_mut(id) {
                *slot = Some(sps);
            }
        } else {
            let (id, pps) = h264::parse_pps(unit)?;
            if let Some(slot) = pps_table.get_mut(id) {
                *slot = Some(pps);
            }
        }
        Ok(())
    })
}

fn visit_avcc<'a>(
    record: &'a [u8],
    mut visit: impl FnMut(u8, &'a [u8]) -> Result<(), VideoError>,
) -> Result<(), VideoError> {
    let sps_count = be_u8(record, 5, "avcC record")? & 0x1F;
    let mut offset = 6;
    for _ in 0..sps_count {
        visit(7, config_nal(record, &mut offset, "avcC record")?)?;
    }
    let pps_count = be_u8(record, offset, "avcC record")?;
    offset = offset
        .checked_add(1)
        .ok_or_else(|| truncated("avcC record"))?;
    for _ in 0..pps_count {
        visit(8, config_nal(record, &mut offset, "avcC record")?)?;
    }
    Ok(())
}

/// Marks the samples whose IRAP slice header carries
/// `no_output_of_prior_pics_flag` 1, R18, from the hvcC record's own
/// parameter set arrays with every sample's in-band ones joined, R19.
/// The MP4 path reads each start sample's slice header against those
/// parameter sets here, so a header that does not parse against them
/// leaves its sample unmarked and the backstop covers what the plan does
/// not know.
fn mark_discarding_iraps(
    data: &[u8],
    record: Option<Range<usize>>,
    sample_format: SampleFormat,
    decoded: &mut [Decoded],
) {
    let mut sps_table = vec![None; h265::SPS_IDS];
    let mut pps_table = vec![None; h265::PPS_IDS];
    // The hvcC record's own parameter set arrays seed the tables. An hev1
    // entry, ISO/IEC 14496-15 E.3, the clause the WebCodecs HEVC
    // registration of June 2026 names for the hvc1 and hev1 codec strings,
    // not available to read, carries its parameter sets in the samples, so
    // its record may have no arrays at all and the samples' own are all
    // there is.
    if let Some(record) = record.and_then(|range| data.get(range)) {
        // A record that does not parse whole seeds nothing and the walk
        // carries on into the samples' own sets, S2.
        let _ = seed_hvcc_record(record, &mut sps_table, &mut pps_table);
    }
    for sample in decoded {
        let Some(bytes) = data.get(sample.range.clone()) else {
            continue;
        };
        // R19: the parameter sets before the first VCL unit of every
        // sample in decode order activate as a decode of the stream does,
        // S3, matching the Annex B walks.
        for nal in leading_parameter_sets(bytes, VideoCodec::H265, sample_format) {
            match (nal.first().copied().unwrap_or(0) >> 1) & 0x3F {
                33 => {
                    if let Ok((id, sps)) = h265::parse_sps(nal)
                        && let Some(slot) = sps_table.get_mut(id)
                    {
                        *slot = Some(sps);
                    }
                }
                34 => {
                    if let Ok((id, pps)) = h265::parse_pps(nal)
                        && let Some(slot) = pps_table.get_mut(id)
                    {
                        *slot = Some(pps);
                    }
                }
                _ => {}
            }
        }
        if !sample.starts_decode {
            continue;
        }
        if let Some(vcl) = first_vcl_nal(bytes, VideoCodec::H265, sample_format) {
            let kind = (vcl.first().copied().unwrap_or(0) >> 1) & 0x3F;
            if let Some((_, _, no_output)) =
                h265::first_slice_poc_lsb(vcl, kind, &sps_table, &pps_table)
                    .ok()
                    .flatten()
            {
                // The sample walk's own mark, an end of sequence CRA's under
                // C.5.2.2, stays. The header bit names a discard for an IDR
                // or BLA only, 7.4.7.1, and a CRA's own NoOutputOfPriorPicsFlag
                // follows its NoRaslOutputFlag, so the header bit of a CRA,
                // nal_unit_type 21, adds nothing here.
                sample.no_output_of_prior_pics |= no_output && kind != 21;
            }
        }
    }
}

/// Seeds the parameter set tables from the hvcC record's own arrays,
/// ISO/IEC 14496-15 8.3.3.1: numOfArrays at byte 22, then each array as a
/// type byte with NAL_unit_type in its low six bits, a 16-bit count, and
/// each unit behind a 16-bit length. An error only stops the seeding, S2.
fn seed_hvcc_record(
    record: &[u8],
    sps_table: &mut [Option<h265::Sps>],
    pps_table: &mut [Option<h265::Pps>],
) -> Result<(), VideoError> {
    visit_hvcc(record, |kind, unit| {
        match kind {
            33 => {
                if let Ok((id, sps)) = h265::parse_sps(unit)
                    && let Some(slot) = sps_table.get_mut(id)
                {
                    *slot = Some(sps);
                }
            }
            34 => {
                if let Ok((id, pps)) = h265::parse_pps(unit)
                    && let Some(slot) = pps_table.get_mut(id)
                {
                    *slot = Some(pps);
                }
            }
            _ => {}
        }
        Ok(())
    })
}

fn visit_hvcc<'a>(
    record: &'a [u8],
    mut visit: impl FnMut(u8, &'a [u8]) -> Result<(), VideoError>,
) -> Result<(), VideoError> {
    let arrays = be_u8(record, 22, "hvcC record")?;
    let mut position = 23;
    for _ in 0..arrays {
        let kind = be_u8(record, position, "hvcC record")? & 0x3F;
        let count = be_u16(record, position + 1, "hvcC record")?;
        position += 3;
        for _ in 0..count {
            visit(kind, config_nal(record, &mut position, "hvcC record")?)?;
        }
    }
    Ok(())
}

fn config_nal<'a>(
    record: &'a [u8],
    offset: &mut usize,
    name: &'static str,
) -> Result<&'a [u8], VideoError> {
    let length = usize::from(be_u16(record, *offset, name)?);
    let start = offset.checked_add(2).ok_or_else(|| truncated(name))?;
    let end = start.checked_add(length).ok_or_else(|| truncated(name))?;
    let unit = record.get(start..end).ok_or_else(|| truncated(name))?;
    *offset = end;
    Ok(unit)
}

/// The parameter sets a platform video decoder accepts as separate NAL units.
#[cfg(any(target_os = "macos", target_os = "linux"))]
pub(super) fn parameter_sets(record: &[u8], codec: VideoCodec) -> Result<Vec<&[u8]>, VideoError> {
    let mut sets = Vec::new();
    let mut add = |unit| {
        sets.try_reserve(1)
            .map_err(|_| VideoError::SampleTableTooLarge)?;
        sets.push(unit);
        Ok(())
    };
    match codec {
        VideoCodec::H264 => visit_avcc(record, |_, unit| add(unit))?,
        VideoCodec::H265 => visit_hvcc(record, |kind, unit| {
            if matches!(kind, 32..=34) {
                add(unit)?;
            }
            Ok(())
        })?,
        VideoCodec::Mpeg2 => {}
    }
    Ok(sets)
}

/// Reads the first video track of an MP4 file.
pub(crate) fn demux(data: &[u8], codec: VideoCodec) -> Result<SampleTable, VideoError> {
    let top = children(data, 0..data.len(), true)?;
    if top.iter().any(|candidate| &candidate.kind == b"moof") {
        return Err(fragmented());
    }
    let moov = top
        .iter()
        .find(|candidate| &candidate.kind == b"moov")
        .copied()
        .ok_or_else(|| malformed("MP4 file", "no moov box"))?;
    // A movie extends box only says fragments may follow. The samples of a
    // file without any movie fragment box are all in the sample tables, so it
    // is read like any other.
    let tracks = children(data, moov.range(), false)?;
    let mut video = None;
    let mut has_audio = false;
    for trak in tracks.iter().filter(|candidate| &candidate.kind == b"trak") {
        match &handler(data, trak)? {
            b"vide" if video.is_none() => video = Some(*trak),
            b"soun" => has_audio = true,
            _ => {}
        }
    }
    let trak = video.ok_or(VideoError::NoVideoStream)?;
    let mdia = require(data, &trak, b"mdia", "MP4 track")?;
    let timescale = media_timescale(data, &require(data, &mdia, b"mdhd", "MP4 track")?)?;
    let minf = require(data, &mdia, b"minf", "MP4 track")?;
    let stbl = require(data, &minf, b"stbl", "MP4 track")?;
    let entry = SampleEntry::read(data, &require(data, &stbl, b"stsd", "MP4 sample table")?)?;
    if entry.codec != codec {
        return Err(VideoError::CodecMismatch {
            expected: codec,
            found: entry.codec,
        });
    }
    let decoded = sample_table(data, &stbl)?;
    let entry_config = entry.configuration(data, &decoded)?;
    let EntryConfig {
        info,
        description,
        sample_format,
        description_has_sps,
    } = entry_config;
    // The stream's own start points, scanned once here so a plan never
    // re-reads the samples. The container's `stss` claim stays beside it.
    // The end of sequence facts ride the same walk, R11: an end of
    // sequence NAL unit before a CRA picture gives it NoRaslOutputFlag 1,
    // H.265 8.1.3, whether it shares the CRA's own sample or closes the
    // one before it. A CRA first in the bitstream has NoRaslOutputFlag 1
    // on its own, 8.1.3, which is the walk's own start for an HEVC stream
    // and nothing for H.264, whose pictures carry no such flag.
    let mut after_end_of_sequence = codec == VideoCodec::H265;
    let mut decoded = decoded
        .into_iter()
        .map(|mut sample| {
            let head = data
                .get(sample.range.clone())
                .map(|bytes| sample_head(bytes, codec, sample_format));
            sample.starts_decode = head.is_some_and(|head| head.starts_decode);
            let (eos_before, eos_after) = data
                .get(sample.range.clone())
                .map(|bytes| match codec {
                    VideoCodec::H265 => h265::end_of_sequence_facts(bytes, sample_format),
                    _ => (false, false),
                })
                .unwrap_or((false, false));
            if let Some(head) = head {
                if head.cra {
                    if eos_before || after_end_of_sequence {
                        sample.no_rasl_output = true;
                        // C.5.2.2: that CRA's NoOutputOfPriorPicsFlag is 1
                        // whatever its own slice header says, so the
                        // pictures waiting before it are not output and the
                        // plan flushes them first.
                        sample.no_output_of_prior_pics = true;
                    }
                } else if head.starts_decode && codec == VideoCodec::H265 {
                    // An IDR or BLA picture carries NoRaslOutputFlag 1,
                    // H.265 8.1.3, so its marks are the byte stream walk's.
                    // An H.264 IDR carries no such flag, h264's own walk
                    // marking none, so the branch is the codec's.
                    sample.no_rasl_output = true;
                }
            }
            after_end_of_sequence = eos_after;
            sample
        })
        .collect::<Vec<_>>();
    // The flag 1 of each start picture's own slice header or dec_ref_pic_marking, R11
    // and R18: the H.264 record is an avcC and the HEVC record an hvcC, so
    // each codec is read by its own scan.
    match entry.codec {
        VideoCodec::H264 => {
            mark_discarding_idrs(data, entry.record.clone(), sample_format, &mut decoded);
        }
        VideoCodec::H265 => {
            mark_discarding_iraps(data, entry.record.clone(), sample_format, &mut decoded);
        }
        VideoCodec::Mpeg2 => {}
    }
    let (samples, timescale) = presentation_order(decoded, Some(timescale))?;
    let colour = merge_colour(info.colour, info.code_points_signalled, entry.colour);
    Ok(SampleTable {
        container: VideoContainer::Mp4,
        samples,
        timescale,
        reassembled: None,
        config: CodecConfig {
            codec_string: info.codec_string.map(|text| match &entry.kind {
                // The string's prefix is the sample entry type, RFC 6381 3.3.
                b"avc3" => text.replacen("avc1", "avc3", 1),
                b"hev1" => text.replacen("hvc1", "hev1", 1),
                _ => text,
            }),
            description,
            description_has_sps,
            sample_format,
            coded_size: info.coded_size,
            visible_size: info.visible_size,
            colour,
            container_colour: entry.colour,
            has_audio,
            interlaced: info.interlaced,
            reorder_frames: info.reorder_frames,
        },
    })
}

/// PS3.5 8.2.8 gives the stream's own characteristics control, field by
/// field, the F-241 lead ruling on review pass 1. The range is the stream's
/// whenever the stream signals one, because the VUI's video_full_range_flag
/// is present whenever video_signal_type_present_flag is set. The code points
/// are the stream's colour description when it has one and the colr box's
/// otherwise, and without either the VUI's inferred 2, unspecified.
fn merge_colour(
    stream: Option<ColourDescription>,
    code_points_signalled: bool,
    colr: Option<ColourDescription>,
) -> Option<ColourDescription> {
    match (stream, colr) {
        (Some(stream), Some(colr)) if !code_points_signalled => Some(ColourDescription {
            code_point_source: colr.code_point_source,
            colour_primaries: colr.colour_primaries,
            transfer_characteristics: colr.transfer_characteristics,
            matrix_coefficients: colr.matrix_coefficients,
            ..stream
        }),
        (Some(stream), _) => Some(stream),
        (None, colr) => colr,
    }
}

fn fragmented() -> VideoError {
    VideoError::Unsupported {
        feature: "a fragmented MP4 file, whose samples are in movie fragments,",
    }
}

/// ISO/IEC 14496-12:2012 8.4.2.2. The 32-bit timescale follows two 32-bit
/// timestamps in version 0 and two 64-bit timestamps in version 1.
fn media_timescale(data: &[u8], mdhd: &Mp4Box) -> Result<std::num::NonZeroU32, VideoError> {
    let offset = match be_u8(mdhd.bytes(data), 0, "MP4 media header")? {
        0 => FULL_BOX + 8,
        1 => FULL_BOX + 16,
        _ => return Err(malformed("MP4 media header", "a version other than 0 or 1")),
    };
    std::num::NonZeroU32::new(be_u32(mdhd.bytes(data), offset, "MP4 media header")?)
        .ok_or_else(|| malformed("MP4 media header", "a time scale of zero"))
}

/// The first sample description of the track.
struct SampleEntry {
    kind: [u8; 4],
    codec: VideoCodec,
    /// The avcC or hvcC body.
    record: Option<Range<usize>>,
    colour: Option<ColourDescription>,
}

/// What a sample entry's decoder configuration gives the table: the
/// stream's own facts, the description record the file carries, how its
/// samples are framed, and whether that record carries an SPS, R20.
struct EntryConfig {
    info: StreamInfo,
    description: Option<Vec<u8>>,
    sample_format: SampleFormat,
    description_has_sps: bool,
}

impl SampleEntry {
    /// "Sample description atom": version and flags, a 32-bit entry count,
    /// then the entries, each a box whose type names the format.
    fn read(data: &[u8], stsd: &Mp4Box) -> Result<Self, VideoError> {
        let count = be_u32(stsd.bytes(data), FULL_BOX, "MP4 sample description")?;
        if count == 0 {
            return Err(malformed("MP4 sample description", "no sample entry"));
        }
        let entries = children(data, stsd.body + FULL_BOX + 4..stsd.end, false)?;
        let entry = entries
            .first()
            .ok_or_else(|| malformed("MP4 sample description", "no sample entry"))?;
        if entry.bytes(data).len() < VISUAL_SAMPLE_ENTRY {
            return Err(truncated("MP4 visual sample entry"));
        }
        let boxes = children(data, entry.body + VISUAL_SAMPLE_ENTRY..entry.end, false)?;
        let child = |kind: &[u8; 4]| {
            boxes
                .iter()
                .find(|candidate| &candidate.kind == kind)
                .copied()
        };
        let (codec, record) = match &entry.kind {
            b"avc1" | b"avc3" => (
                VideoCodec::H264,
                Some(child(b"avcC").ok_or_else(|| malformed("MP4 sample entry", "no avcC box"))?),
            ),
            b"hvc1" | b"hev1" => (
                VideoCodec::H265,
                Some(child(b"hvcC").ok_or_else(|| malformed("MP4 sample entry", "no hvcC box"))?),
            ),
            b"mp4v" => {
                let esds =
                    child(b"esds").ok_or_else(|| malformed("MP4 sample entry", "no esds box"))?;
                (mp4v_codec(data, &esds)?, None)
            }
            b"encv" => {
                return Err(VideoError::Unsupported {
                    feature: "an encrypted MP4 video track",
                });
            }
            _ => {
                return Err(VideoError::Unsupported {
                    feature: "an MP4 video sample entry other than avc1, avc3, hvc1, hev1 or mp4v",
                });
            }
        };
        let colour = child(b"colr")
            .map(|colr| colr_box(data, &colr))
            .transpose()?
            .flatten();
        Ok(Self {
            kind: entry.kind,
            codec,
            record: record.map(|found| found.range()),
            colour,
        })
    }

    /// The decoder configuration from the record, or for MPEG-2 from the
    /// first sample's sequence header.
    fn configuration(&self, data: &[u8], decoded: &[Decoded]) -> Result<EntryConfig, VideoError> {
        let record = self
            .record
            .clone()
            .and_then(|range| data.get(range))
            .unwrap_or_default();
        match self.codec {
            VideoCodec::H264 => {
                // AVCDecoderConfigurationRecord, ISO/IEC 14496-15 5.3.3.1,
                // not available to read: configurationVersion,
                // AVCProfileIndication, profile_compatibility and
                // AVCLevelIndication bytes, lengthSizeMinusOne in the low two
                // bits of byte 4, numOfSequenceParameterSets in the low five
                // bits of byte 5, then each SPS behind a 16-bit length.
                let length_size = length_size(be_u8(record, 4, "avcC record")?)?;
                let count = be_u8(record, 5, "avcC record")? & 0x1F;
                // An avc3 entry, ISO/IEC 14496-15 5.4.1, the clause the
                // WebCodecs AVC registration of June 2026 names for the
                // avc1 and avc3 codec strings, not available to read,
                // carries its parameter sets in the samples, so an
                // empty record is not a refusal and the first sample's own
                // SPS describes the stream. An avc1 record still must carry
                // one. The description stays the record the file carries
                // either way, because the samples are length prefixed and
                // the WebCodecs AVC registration reads a description's
                // absence as Annex B chunks.
                let sps = if count == 0 {
                    if &self.kind == b"avc3" {
                        // The clause puts a numOfPictureParameterSets byte
                        // after the empty SPS array, so the record carries
                        // it even with none, S1.
                        let _ = be_u8(record, 6, "avcC record")?;
                        first_sample_sps(data, decoded, self.codec, length_size)?
                    } else {
                        return Err(malformed("avcC record", "no sequence parameter set"));
                    }
                } else {
                    let sps_length = usize::from(be_u16(record, 6, "avcC record")?);
                    record
                        .get(8..8 + sps_length)
                        .ok_or_else(|| truncated("avcC record"))?
                };
                let (_, sps) = h264::parse_sps(sps)?;
                Ok(EntryConfig {
                    info: sps.stream_info("avc1"),
                    description: Some(record.to_vec()),
                    sample_format: length_size,
                    description_has_sps: count != 0,
                })
            }
            VideoCodec::H265 => {
                // HEVCDecoderConfigurationRecord, ISO/IEC 14496-15 8.3.3.1,
                // not available to read: lengthSizeMinusOne in the low two
                // bits of byte 21 and numOfArrays at byte 22, then each array
                // as a byte with NAL_unit_type in its low six bits, a 16-bit
                // count and each unit behind a 16-bit length.
                let length_size = length_size(be_u8(record, 21, "hvcC record")?)?;
                let record_sps = hvcc_sps(record);
                // An hev1 entry, ISO/IEC 14496-15 E.3, the clause the
                // WebCodecs HEVC registration of June 2026 names for the
                // hvc1 and hev1 codec strings, not available to read,
                // carries its parameter sets in the samples, so a
                // record that parses whole without an SPS array is not a
                // refusal and the first sample's own SPS describes the
                // stream. An hvc1 record still must carry one, and a record
                // that does not parse whole is a refusal either way, S1.
                // The description stays the record the file carries either
                // way, because the samples are length prefixed and the
                // WebCodecs HEVC registration reads a description's absence
                // as Annex B chunks.
                let sps = match record_sps {
                    Ok(Some(sps)) => sps,
                    Ok(None) if &self.kind == b"hev1" => {
                        first_sample_sps(data, decoded, self.codec, length_size)?
                    }
                    Ok(None) => {
                        return Err(malformed("hvcC record", "no sequence parameter set"));
                    }
                    Err(error) => return Err(error),
                };
                let (_, sps) = h265::parse_sps(sps)?;
                Ok(EntryConfig {
                    info: sps.stream_info("hvc1"),
                    description: Some(record.to_vec()),
                    sample_format: length_size,
                    description_has_sps: record_sps.is_ok_and(|sps| sps.is_some()),
                })
            }
            VideoCodec::Mpeg2 => {
                // The sequence header travels in the samples, so the first
                // sample in decode order describes the stream.
                let first = decoded
                    .first()
                    .and_then(|sample| data.get(sample.range.clone()))
                    .ok_or(VideoError::Empty)?;
                let (_, info) = mpeg2::access_units(first)?;
                Ok(EntryConfig {
                    info,
                    description: None,
                    sample_format: SampleFormat::StartCodes,
                    description_has_sps: false,
                })
            }
        }
    }
}

fn length_size(byte: u8) -> Result<SampleFormat, VideoError> {
    match (byte & 0x03) + 1 {
        3 => Err(malformed(
            "decoder configuration record",
            "a NAL unit length field of three bytes",
        )),
        size => Ok(SampleFormat::LengthPrefixed { length_size: size }),
    }
}

/// The first SPS NAL unit, nal_unit_type 33, of the hvcC arrays, or None
/// when the record parses whole and carries no SPS array. The whole
/// declared array walk completes before a retained SPS returns, so a
/// record with an unchecked tail is a refusal even when an SPS was
/// already found, and a read past the record's own end is still a
/// refusal, S1.
fn hvcc_sps(record: &[u8]) -> Result<Option<&[u8]>, VideoError> {
    let arrays = be_u8(record, 22, "hvcC record")?;
    let mut position = 23usize;
    let mut sps = None;
    for _ in 0..arrays {
        let kind = be_u8(record, position, "hvcC record")? & 0x3F;
        let count = be_u16(record, position + 1, "hvcC record")?;
        position += 3;
        for _ in 0..count {
            let length = usize::from(be_u16(record, position, "hvcC record")?);
            let unit = record
                .get(position + 2..position + 2 + length)
                .ok_or_else(|| truncated("hvcC record"))?;
            if kind == 33 && sps.is_none() {
                sps = Some(unit);
            }
            position += 2 + length;
        }
    }
    Ok(sps)
}

/// The first in-band SPS of the first sample in decode order, for an avc3
/// or hev1 entry whose record carries none. The entry types carry their
/// parameter sets in the samples, ISO/IEC 14496-15 5.4.1 and E.3, the
/// clauses the WebCodecs AVC and HEVC registrations of June 2026 name for
/// the codec strings, not available to read, so the sample's own set
/// describes the stream.
fn first_sample_sps<'a>(
    data: &'a [u8],
    decoded: &[Decoded],
    codec: VideoCodec,
    format: SampleFormat,
) -> Result<&'a [u8], VideoError> {
    let first = decoded.first().ok_or(VideoError::Empty)?;
    let bytes = data
        .get(first.range.clone())
        .ok_or_else(|| truncated("MP4 sample data"))?;
    leading_parameter_sets(bytes, codec, format)
        .into_iter()
        .find(|nal| match codec {
            VideoCodec::H264 => nal.first().copied().unwrap_or(0) & 0x1F == 7,
            VideoCodec::H265 => (nal.first().copied().unwrap_or(0) >> 1) & 0x3F == 33,
            VideoCodec::Mpeg2 => false,
        })
        .ok_or_else(|| malformed("MP4 sample entry", "no in-band sequence parameter set"))
}

/// The codec of an mp4v entry from its esds box: version and flags, then an
/// ES_Descriptor, tag 3, holding a DecoderConfigDescriptor, tag 4, whose
/// first byte is objectTypeIndication. ISO/IEC 14496-1 7.2.6.5 and 7.2.6.6
/// were not available to read. The MP4 registration authority's object type
/// list gives 0x60 to 0x65 as ISO/IEC 13818-2 video.
fn mp4v_codec(data: &[u8], esds: &Mp4Box) -> Result<VideoCodec, VideoError> {
    let body = data.get(esds.body + FULL_BOX..esds.end).unwrap_or_default();
    let (tag, mut position) = descriptor(body, 0)?;
    if tag != 3 {
        return Err(malformed("esds box", "no ES_Descriptor"));
    }
    // ES_ID, then a flags byte: streamDependenceFlag, URL_Flag and
    // OCRstreamFlag in its top three bits.
    let flags = be_u8(body, position + 2, "esds box")?;
    position += 3;
    if flags & 0x80 != 0 {
        position += 2; // dependsOn_ES_ID
    }
    if flags & 0x40 != 0 {
        position += 1 + usize::from(be_u8(body, position, "esds box")?); // URLlength and URLstring
    }
    if flags & 0x20 != 0 {
        position += 2; // OCR_ES_Id
    }
    let (tag, position) = descriptor(body, position)?;
    if tag != 4 {
        return Err(malformed("esds box", "no DecoderConfigDescriptor"));
    }
    match be_u8(body, position, "esds box")? {
        0x60..=0x65 => Ok(VideoCodec::Mpeg2),
        _ => Err(VideoError::Unsupported {
            feature: "an mp4v track that is not ISO/IEC 13818-2 video",
        }),
    }
}

/// A descriptor tag and the position of its body, after a size of one to
/// four bytes, each carrying seven bits and a continuation bit.
fn descriptor(body: &[u8], position: usize) -> Result<(u8, usize), VideoError> {
    let tag = be_u8(body, position, "esds box")?;
    let mut at = position + 1;
    for _ in 0..4 {
        let byte = be_u8(body, at, "esds box")?;
        at += 1;
        if byte & 0x80 == 0 {
            return Ok((tag, at));
        }
    }
    Err(malformed(
        "esds box",
        "a descriptor size longer than four bytes",
    ))
}

/// ISO/IEC 14496-12:2012 8.5.2.2 places the range flag after the three 16-bit
/// `nclx` colour code points. QuickTime's `nclc` carries the three indexes
/// without the range byte. ICC profile types carry no colour code points.
fn colr_box(data: &[u8], colr: &Mp4Box) -> Result<Option<ColourDescription>, VideoError> {
    let kind = be::<4>(colr.bytes(data), 0, "colr box")?;
    let full_range = match &kind {
        b"nclx" => be_u8(colr.bytes(data), 10, "colr box")? & 0x80 != 0,
        b"nclc" => false,
        _ => return Ok(None),
    };
    Ok(Some(ColourDescription {
        code_point_source: ColourSource::ColrBox,
        range_source: ColourSource::ColrBox,
        colour_primaries: be_u16(colr.bytes(data), 4, "colr box")?,
        transfer_characteristics: be_u16(colr.bytes(data), 6, "colr box")?,
        matrix_coefficients: be_u16(colr.bytes(data), 8, "colr box")?,
        full_range,
    }))
}

/// Every sample of the track in decode order with its file range, its
/// composition time and its sync flag.
fn sample_table(data: &[u8], stbl: &Mp4Box) -> Result<Vec<Decoded>, VideoError> {
    let boxes = children(data, stbl.range(), false)?;
    let child = |kind: &[u8; 4]| {
        boxes
            .iter()
            .find(|candidate| &candidate.kind == kind)
            .copied()
    };
    let stsz = match child(b"stsz") {
        Some(found) => found,
        None if child(b"stz2").is_some() => {
            return Err(VideoError::Unsupported {
                feature: "the compact sample size box stz2",
            });
        }
        None => return Err(malformed("MP4 sample table", "no sample size box")),
    };
    let sizes = SampleSizes::read(data, &stsz)?;
    let count = sizes.count;
    let mut decoded: Vec<Decoded> = Vec::with_capacity(count);

    // "Time-to-sample atom": runs of a 32-bit sample count and a 32-bit
    // delta. The decode time of a sample is the sum of the deltas before it.
    let stts =
        child(b"stts").ok_or_else(|| malformed("MP4 sample table", "no time-to-sample box"))?;
    let mut time = 0i64;
    for (run_count, delta) in runs(data, &stts, "MP4 time-to-sample box")? {
        for _ in 0..run_count {
            if decoded.len() == count {
                return Err(malformed(
                    "MP4 time-to-sample box",
                    "more samples than the sample size box",
                ));
            }
            decoded.push(Decoded {
                range: 0..0,
                key: (0, time),
                pts: Some(time),
                random_access: true,
                starts_decode: true,
                no_output_of_prior_pics: false,
                no_rasl_output: false,
            });
            time = time
                .checked_add(i64::from(delta))
                .ok_or_else(|| malformed("MP4 time-to-sample box", "a decode time over 2^63"))?;
        }
    }
    if decoded.len() != count {
        return Err(malformed(
            "MP4 time-to-sample box",
            "fewer samples than the sample size box",
        ));
    }

    // ISO/IEC 14496-12:2012 8.6.1.3 defines unsigned version 0 offsets
    // and signed version 1 offsets.
    if let Some(ctts) = child(b"ctts") {
        let signed = match be_u8(ctts.bytes(data), 0, "MP4 composition offset box")? {
            0 => false,
            1 => true,
            _ => {
                return Err(malformed(
                    "MP4 composition offset box",
                    "a version other than 0 or 1",
                ));
            }
        };
        let mut samples = decoded.iter_mut();
        for (run_count, raw) in runs(data, &ctts, "MP4 composition offset box")? {
            let offset = if signed {
                i64::from(i32::from_be_bytes(raw.to_be_bytes()))
            } else if raw > 0x7FFF_FFFF {
                // QuickTime would interpret this version 0 value as negative.
                return Err(malformed(
                    "MP4 composition offset box",
                    "a version 0 offset of 2^31 or more, which QuickTime reads as negative",
                ));
            } else {
                i64::from(raw)
            };
            for _ in 0..run_count {
                let sample = samples.next().ok_or_else(|| {
                    malformed("MP4 composition offset box", "more samples than the track")
                })?;
                let pts =
                    sample.key.1.checked_add(offset).ok_or_else(|| {
                        malformed("MP4 composition offset box", "a time over 2^63")
                    })?;
                sample.key = (0, pts);
                sample.pts = Some(pts);
            }
        }
        if samples.next().is_some() {
            return Err(malformed(
                "MP4 composition offset box",
                "fewer samples than the track",
            ));
        }
    }

    // "Sync sample atom": one-based sample numbers in increasing order.
    // Absent, every sample is a sync sample.
    if let Some(stss) = child(b"stss") {
        decoded
            .iter_mut()
            .for_each(|sample| sample.random_access = false);
        let entries = be_u32(stss.bytes(data), FULL_BOX, "MP4 sync sample box")?;
        let mut previous = 0u32;
        for entry in 0..to_usize(entries, "MP4 sync sample box")? {
            let number = be_u32(
                stss.bytes(data),
                FULL_BOX + 4 + entry * 4,
                "MP4 sync sample box",
            )?;
            if number <= previous {
                return Err(malformed(
                    "MP4 sync sample box",
                    "a sample number of 0 or out of order",
                ));
            }
            previous = number;
            let sample = decoded
                .get_mut(to_usize(number - 1, "MP4 sync sample box")?)
                .ok_or_else(|| {
                    malformed(
                        "MP4 sync sample box",
                        "a sample number past the last sample",
                    )
                })?;
            sample.random_access = true;
        }
    } else {
        // Absent stss, every sample claims random access from the container,
        // and the scan below decides which of them actually start a decode.
        decoded
            .iter_mut()
            .for_each(|sample| sample.random_access = true);
    }

    // "Sample-to-chunk atom" with "Chunk offset atom": chunks of samples at
    // file offsets, each sample following the one before it in its chunk.
    let offsets = ChunkOffsets::read(data, &boxes)?;
    let stsc =
        child(b"stsc").ok_or_else(|| malformed("MP4 sample table", "no sample-to-chunk box"))?;
    let stsc_entries = to_usize(
        be_u32(stsc.bytes(data), FULL_BOX, "MP4 sample-to-chunk box")?,
        "MP4 sample-to-chunk box",
    )?;
    let stsc_body = stsc.bytes(data);
    let mut samples = decoded.iter_mut().enumerate();
    for entry in 0..stsc_entries {
        let at = FULL_BOX + 4 + entry * 12;
        let first_chunk = be_u32(stsc_body, at, "MP4 sample-to-chunk box")?;
        let per_chunk = be_u32(stsc_body, at + 4, "MP4 sample-to-chunk box")?;
        if be_u32(stsc_body, at + 8, "MP4 sample-to-chunk box")? != 1 {
            return Err(VideoError::Unsupported {
                feature: "an MP4 track with more than one sample description",
            });
        }
        let next_chunk = if entry + 1 < stsc_entries {
            be_u32(stsc_body, at + 12, "MP4 sample-to-chunk box")?
        } else {
            offsets
                .count
                .checked_add(1)
                .ok_or_else(|| malformed("MP4 chunk offset box", "too many chunks"))?
        };
        if first_chunk == 0 || next_chunk <= first_chunk {
            return Err(malformed(
                "MP4 sample-to-chunk box",
                "chunk numbers not one-based and increasing",
            ));
        }
        for chunk in first_chunk..next_chunk {
            let mut position = offsets.get(data, chunk - 1)?;
            for _ in 0..per_chunk {
                let (index, sample) = samples.next().ok_or_else(|| {
                    malformed("MP4 sample-to-chunk box", "more samples than the track")
                })?;
                let size = sizes.get(data, index)?;
                let end = position
                    .checked_add(size)
                    .filter(|end| *end <= data.len())
                    .ok_or_else(|| truncated("MP4 sample data"))?;
                sample.range = position..end;
                position = end;
            }
        }
    }
    if samples.next().is_some() {
        return Err(malformed(
            "MP4 sample-to-chunk box",
            "fewer samples than the track",
        ));
    }
    Ok(decoded)
}

/// The (count, value) pairs of a box laid out as version and flags, a
/// 32-bit entry count and pairs of 32-bit fields.
fn runs<'a>(
    data: &'a [u8],
    table: &Mp4Box,
    structure: &'static str,
) -> Result<impl Iterator<Item = (u32, u32)> + 'a, VideoError> {
    let body = table.bytes(data);
    let entries = to_usize(be_u32(body, FULL_BOX, structure)?, structure)?;
    let start = FULL_BOX + 4;
    let bytes = entries.checked_mul(8).ok_or_else(|| truncated(structure))?;
    let pairs = start
        .checked_add(bytes)
        .and_then(|end| body.get(start..end))
        .ok_or_else(|| truncated(structure))?;
    Ok(pairs.chunks_exact(8).map(|pair| {
        let mut count = [0u8; 4];
        let mut value = [0u8; 4];
        count.copy_from_slice(pair.get(..4).unwrap_or(&[0; 4]));
        value.copy_from_slice(pair.get(4..).unwrap_or(&[0; 4]));
        (u32::from_be_bytes(count), u32::from_be_bytes(value))
    }))
}

/// "Sample size atom": version and flags, a 32-bit constant size, a 32-bit
/// count, and when the constant is 0 one 32-bit size per sample.
struct SampleSizes {
    constant: usize,
    stsz: Mp4Box,
    count: usize,
}

/// The first per-sample size in a sample size box body.
const SAMPLE_SIZE_TABLE: usize = FULL_BOX + 8;

impl SampleSizes {
    fn read(data: &[u8], stsz: &Mp4Box) -> Result<Self, VideoError> {
        let constant = to_usize(
            be_u32(stsz.bytes(data), FULL_BOX, "MP4 sample size box")?,
            "MP4 sample size box",
        )?;
        let count = to_usize(
            be_u32(stsz.bytes(data), FULL_BOX + 4, "MP4 sample size box")?,
            "MP4 sample size box",
        )?;
        if count > MAX_SAMPLES {
            return Err(VideoError::TooManySamples);
        }
        // A constant sample size is backed by `count * constant` bytes of
        // file alone, so a small file with a one-byte constant could ask for
        // a table of `count` records here. The allocation bound refuses that
        // before `sample_table` sizes its `Vec` from the count.
        if count > MAX_TABLE_SAMPLES {
            return Err(VideoError::SampleTableTooLarge);
        }
        // Each count is bounded by bytes that exist before anything is
        // allocated for it: a table of four bytes a sample, or samples of a
        // constant size that must fit the file.
        let backed = if constant == 0 {
            count
                .checked_mul(4)
                .and_then(|bytes| SAMPLE_SIZE_TABLE.checked_add(bytes))
                .is_some_and(|end| end <= stsz.bytes(data).len())
        } else {
            count
                .checked_mul(constant)
                .is_some_and(|bytes| bytes <= data.len())
        };
        if !backed {
            return Err(truncated("MP4 sample size box"));
        }
        Ok(Self {
            constant,
            stsz: *stsz,
            count,
        })
    }

    fn get(&self, data: &[u8], index: usize) -> Result<usize, VideoError> {
        if self.constant != 0 {
            return Ok(self.constant);
        }
        to_usize(
            be_u32(
                self.stsz.bytes(data),
                SAMPLE_SIZE_TABLE + index * 4,
                "MP4 sample size box",
            )?,
            "MP4 sample size box",
        )
    }
}

/// "Chunk offset atom", 32-bit offsets in stco or 64-bit ones in co64.
struct ChunkOffsets {
    table: Mp4Box,
    wide: bool,
    count: u32,
}

/// The first offset in a chunk offset box body.
const CHUNK_OFFSET_TABLE: usize = FULL_BOX + 4;

impl ChunkOffsets {
    fn read(data: &[u8], boxes: &[Mp4Box]) -> Result<Self, VideoError> {
        let (found, wide) = match boxes.iter().find(|candidate| &candidate.kind == b"stco") {
            Some(stco) => (*stco, false),
            None => (
                boxes
                    .iter()
                    .find(|candidate| &candidate.kind == b"co64")
                    .copied()
                    .ok_or_else(|| malformed("MP4 sample table", "no chunk offset box"))?,
                true,
            ),
        };
        let count = be_u32(found.bytes(data), FULL_BOX, "MP4 chunk offset box")?;
        let width = if wide { 8 } else { 4 };
        let end = to_usize(count, "MP4 chunk offset box")?
            .checked_mul(width)
            .and_then(|bytes| bytes.checked_add(CHUNK_OFFSET_TABLE));
        if end.is_none_or(|end| end > found.bytes(data).len()) {
            return Err(truncated("MP4 chunk offset box"));
        }
        Ok(Self {
            table: found,
            wide,
            count,
        })
    }

    /// The offset of the zero-based chunk `index`.
    fn get(&self, data: &[u8], index: u32) -> Result<usize, VideoError> {
        if index >= self.count {
            return Err(malformed(
                "MP4 sample-to-chunk box",
                "a chunk number past the last chunk",
            ));
        }
        let index = to_usize(index, "MP4 chunk offset box")?;
        if self.wide {
            usize::try_from(be_u64(
                self.table.bytes(data),
                CHUNK_OFFSET_TABLE + index * 8,
                "MP4 chunk offset box",
            )?)
            .map_err(|_| truncated("MP4 sample data"))
        } else {
            to_usize(
                be_u32(
                    self.table.bytes(data),
                    CHUNK_OFFSET_TABLE + index * 4,
                    "MP4 chunk offset box",
                )?,
                "MP4 chunk offset box",
            )
        }
    }
}
