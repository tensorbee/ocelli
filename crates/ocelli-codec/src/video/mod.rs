//! Video stream demuxing for the DICOM video transfer syntaxes, F-241 and
//! F-242.
//!
//! PS3.5 8.2.5 to 8.2.11 put an MPEG-2, H.264 or HEVC stream in a container:
//! MP4 or MPEG-TS for H.264 and HEVC, and for MPEG-2 also a bare elementary
//! stream, a program stream or a bare PES. [`demux`] reads MP4, MPEG-TS, an
//! Annex B byte stream, an MPEG-2 elementary stream, a program stream and a
//! bare PES into one [`SampleTable`], a sample per displayed frame in
//! presentation order.
//!
//! Frame N of a video is `samples()[N]`, the N-th sample in presentation
//! order. It is never a time multiplied by a frame rate.

use std::{error::Error, fmt, num::NonZeroU32, ops::Range};

mod annexb;
mod bits;
mod h264;
mod h265;
mod mp4;
pub mod mpeg2;
mod pes;
mod ps;
mod table;
mod ts;

use table::MAX_TABLE_SAMPLES;

/// The codec a DICOM transfer syntax names, PS3.6 Table A-1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VideoCodec {
    /// Rec. ITU-T H.262, MPEG-2 video.
    Mpeg2,
    /// Rec. ITU-T H.264, MPEG-4 AVC.
    H264,
    /// Rec. ITU-T H.265, HEVC.
    H265,
}

/// The container a stream was found in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VideoContainer {
    /// An ISO base media file, MP4.
    Mp4,
    /// An MPEG-2 transport stream, Rec. ITU-T H.222.0.
    MpegTs,
    /// An H.264 or HEVC byte stream, Annex B of Rec. ITU-T H.264 or H.265.
    AnnexB,
    /// A bare MPEG-2 video elementary stream, Rec. ITU-T H.262.
    Mpeg2Es,
    /// An MPEG-2 program stream, Rec. ITU-T H.222.0 clause 2.5.
    ProgramStream,
    /// A bare stream of MPEG-2 PES packets, Rec. ITU-T H.222.0 clause 2.4.3.
    BarePes,
}

/// How the NAL units or start codes of one sample are framed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SampleFormat {
    /// Each NAL unit follows a big-endian length field of this many bytes,
    /// the MP4 form a WebCodecs `description` record goes with.
    LengthPrefixed {
        /// The length field size in bytes, 1, 2 or 4.
        length_size: u8,
    },
    /// Start code prefixed units, an Annex B byte stream or MPEG-2 video.
    StartCodes,
}

/// A picture size in luma samples.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FrameSize {
    /// Width in luma samples.
    pub width: u32,
    /// Height in luma samples.
    pub height: u32,
}

/// Where a colour description was read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ColourSource {
    /// The VUI of the H.264 or HEVC sequence parameter set.
    Vui,
    /// The sequence display extension of an MPEG-2 stream.
    SequenceDisplayExtension,
    /// The `colr` box of the MP4 sample entry.
    ColrBox,
}

/// A colour description as the stream or container signals it, the code
/// points of Rec. ITU-T H.273. The demuxer reports the values and chooses
/// nothing. The conversion selects the matrix and range from them.
///
/// The precedence is per field, because PS3.5 8.2.8 gives the stream's own
/// characteristics control. The range is the stream's whenever the stream
/// signals one, and the code points are the stream's when it signals them and
/// the `colr` box's otherwise, so the two fields can come from two places.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ColourDescription {
    /// Where the three code points were read.
    pub code_point_source: ColourSource,
    /// Where `full_range` was read.
    pub range_source: ColourSource,
    /// colour_primaries.
    pub colour_primaries: u16,
    /// transfer_characteristics.
    pub transfer_characteristics: u16,
    /// matrix_coefficients.
    pub matrix_coefficients: u16,
    /// video_full_range_flag, or the colr box full range flag. MPEG-2 has no
    /// such flag, so it is false there.
    pub full_range: bool,
}

/// What a decoder needs to be configured, and what the inspector names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecConfig {
    /// The WebCodecs codec string. None for MPEG-2, which has no WebCodecs
    /// registration.
    pub codec_string: Option<String>,
    /// The avcC or hvcC record body for a WebCodecs `description`, present
    /// only for MP4, where the samples are length prefixed.
    pub description: Option<Vec<u8>>,
    /// Whether the description record carries a sequence parameter set the
    /// decoder can be configured from. False without a record, R20, and
    /// false for an avc3 entry with `numOfSequenceParameterSets` 0 or an
    /// hev1 entry whose record carries no SPS array, where the parameter
    /// sets travel in the samples.
    pub description_has_sps: bool,
    /// How each sample is framed.
    pub sample_format: SampleFormat,
    /// The coded picture size, before any cropping.
    pub coded_size: FrameSize,
    /// The displayed size after the conformance or cropping window.
    pub visible_size: FrameSize,
    /// The colour description, or None when neither the stream nor the
    /// container signals one.
    pub colour: Option<ColourDescription>,
    /// The container's own colour description, the MP4 sample entry's
    /// `colr` box, exactly as read and whatever [`Self::colour`] took from
    /// it, so a caller can see a box the stream's own description
    /// overrides. None for a container with no such box.
    pub container_colour: Option<ColourDescription>,
    /// Whether the container carries an audio track.
    pub has_audio: bool,
    /// Whether the stream signals interlaced coding.
    pub interlaced: bool,
    /// The stream's own bound on the frames that precede a frame in
    /// decoding order and follow it in output order:
    /// `max_num_reorder_frames` of the H.264 VUI's bitstream restriction,
    /// E.2.1, or `sps_max_num_reorder_pics` of the highest sub-layer, H.265
    /// 7.4.3.2.1. None when the stream signals no such bound, and for
    /// MPEG-2, which has no such field. This is a property of the stream,
    /// not of any decoder's output timing, and the bridge's plan model
    /// raises its starting depth to it.
    pub reorder_frames: Option<u32>,
}

/// Display crop and code depth directly from a supported 4:2:0 SPS.
#[cfg(any(target_os = "macos", target_os = "linux"))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlatformVideoLayout {
    /// Picture dimensions before the bitstream crop.
    pub coded: FrameSize,
    /// Visible picture dimensions after the bitstream crop.
    pub visible: FrameSize,
    /// Left crop in luma samples.
    pub left: u32,
    /// Top crop in luma samples.
    pub top: u32,
    /// The common luma and chroma bit depth.
    pub depth: u32,
}

/// Read the authoritative layout when every supplied SPS agrees with the
/// platform's supported progressive 4:2:0 layout.
///
/// # Errors
///
/// Returns a named SPS parse error for a truncated or malformed NAL unit.
#[cfg(any(target_os = "macos", target_os = "linux"))]
pub fn platform_video_layout(
    codec: VideoCodec,
    parameter_sets: &[&[u8]],
) -> Result<Option<PlatformVideoLayout>, VideoError> {
    let mut result = None;
    for unit in parameter_sets {
        let layout = match codec {
            VideoCodec::H264 if unit.first().is_some_and(|byte| byte & 31 == 7) => {
                h264::parse_sps(unit)?.1.platform_layout
            }
            VideoCodec::H265 if unit.first().is_some_and(|byte| (byte >> 1) & 63 == 33) => {
                h265::parse_sps(unit)?.1.platform_layout
            }
            _ => continue,
        };
        if layout.is_none() || result.is_some_and(|prior| Some(prior) != layout) {
            return Ok(None);
        }
        result = layout;
    }
    Ok(result)
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
impl CodecConfig {
    /// Separate parameter-set NAL units for a platform decode session.
    ///
    /// Uses the configuration record when it provides an SPS and the
    /// initial access unit otherwise, as the demuxer does.
    ///
    /// # Errors
    ///
    /// Refuses a truncated ISO/IEC 14496-15 configuration record.
    pub fn platform_parameter_sets<'a>(
        &'a self,
        codec: VideoCodec,
        first_access_unit: &'a [u8],
    ) -> Result<Vec<&'a [u8]>, VideoError> {
        if let Some(record) = self
            .description
            .as_deref()
            .filter(|_| self.description_has_sps)
        {
            return mp4::parameter_sets(record, codec);
        }
        Ok(leading_parameter_sets(
            first_access_unit,
            codec,
            self.sample_format,
        ))
    }
}

/// Whether every in-band parameter set in this access unit is already
/// represented in the platform session's format description.
///
/// H.264 Table 7-1 and H.265 Table 7.1 distinguish these from slices.
#[cfg(any(target_os = "macos", target_os = "linux"))]
#[must_use]
pub fn platform_parameter_sets_match(
    codec: VideoCodec,
    format: SampleFormat,
    sample: &[u8],
    configured: &[&[u8]],
) -> bool {
    nal_units(sample, format).all(|nal| {
        let Some(&first) = nal.first() else {
            return false;
        };
        let parameter_set = match codec {
            VideoCodec::H264 => matches!(first & 31, 7 | 8),
            VideoCodec::H265 => matches!((first >> 1) & 63, 32..=34),
            VideoCodec::Mpeg2 => false,
        };
        !parameter_set || configured.contains(&nal)
    })
}

#[cfg(all(test, any(target_os = "macos", target_os = "linux")))]
#[test]
fn native_parameter_sets_accept_repetition_and_refuse_a_changed_configuration() {
    let sequence = [0x67, 0x64];
    let picture = [0x68, 0x0f];
    let configured: &[&[u8]] = &[&sequence, &picture];
    let same = [
        0, 0, 1, 0x67, 0x64, 0, 0, 1, 0x68, 0x0f, 0, 0, 1, 0x65, 0x10,
    ];
    let different = [0, 0, 1, 0x68, 0x0e, 0, 0, 1, 0x65, 0x10];
    assert!(platform_parameter_sets_match(
        VideoCodec::H264,
        SampleFormat::StartCodes,
        &same,
        configured
    ));
    assert!(!platform_parameter_sets_match(
        VideoCodec::H264,
        SampleFormat::StartCodes,
        &different,
        configured
    ));
}

/// Annex B NAL contents before any following prefix or trailing zero bytes.
#[cfg(any(target_os = "macos", target_os = "linux"))]
pub fn annex_b_nal_units(sample: &[u8]) -> impl Iterator<Item = &[u8]> {
    bits::units(sample).filter_map(|unit| sample.get(unit.payload..unit.end))
}

/// One displayed frame.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Sample {
    /// The sample's bytes, within the buffer [`SampleTable::sample_data`]
    /// chooses.
    pub range: Range<usize>,
    /// The presentation time in units of [`SampleTable::timescale`], or the
    /// frame's presentation position when the timescale is None. For MP4 it
    /// is the composition time, decode time plus composition offset, without
    /// the edit list, so it can differ from a player's time by the edit list's
    /// constant shift. For a transport stream it is the PTS, unwrapped.
    pub pts: i64,
    /// The position of this sample in decode order.
    pub decode_index: usize,
    /// Whether the container marks the sample as a random access point. An
    /// MP4 `stss` also marks an open-GOP non-IDR I picture, so this is the
    /// container's claim and not the stream's own.
    pub random_access: bool,
    /// Whether a decode may start at this sample, from the stream's own NAL
    /// types: an H.264 IDR, nal_unit_type 5, or an HEVC IRAP picture, 16 to
    /// 23, whose RASL leading pictures the decoder drops at a CRA. A `stss`
    /// sample that is not an IDR is not a start point, and a frame in an
    /// open group decodes from the previous IDR, the bridge part's carried
    /// note and its phase 2 review ruling.
    pub starts_decode: bool,
    /// Whether the picture, decoded mid-sequence, discards the pictures
    /// waiting before it instead of outputting them: an H.264 IDR whose
    /// dec_ref_pic_marking carried `no_output_of_prior_pics_flag` 1, C.4.4,
    /// an HEVC IDR or BLA whose slice segment header carried the flag,
    /// 7.3.6.1 with C.5.2.2, or an HEVC CRA with `NoRaslOutputFlag` 1,
    /// which C.5.2.2 makes `NoOutputOfPriorPicsFlag` 1 whatever the header
    /// says, 7.4.7.1 giving the header bit its meaning for an IDR or BLA
    /// only. The plan schedules the flush that outputs them before the
    /// picture is queued.
    pub no_output_of_prior_pics: bool,
    /// The picture's own `NoRaslOutputFlag`, H.265 8.1.3. A CRA with it 1
    /// drops its RASL leading pictures in every decode, like a BLA's, so
    /// the plan refuses such a RASL target by name.
    pub no_rasl_output: bool,
}

/// The demuxed table, a sample per displayed frame in presentation order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SampleTable {
    container: VideoContainer,
    samples: Vec<Sample>,
    timescale: Option<NonZeroU32>,
    reassembled: Option<Vec<u8>>,
    config: CodecConfig,
}

impl SampleTable {
    /// Actual owned allocation capacities, excluding the inline table itself.
    /// None refuses accounting overflow rather than guessing a smaller charge.
    #[must_use]
    pub fn heap_bytes(&self) -> Option<usize> {
        self.samples
            .capacity()
            .checked_mul(size_of::<Sample>())
            .and_then(|n| n.checked_add(self.reassembled.as_ref().map_or(0, Vec::capacity)))
            .and_then(|n| {
                n.checked_add(
                    self.config
                        .codec_string
                        .as_ref()
                        .map_or(0, String::capacity),
                )
            })
            .and_then(|n| n.checked_add(self.config.description.as_ref().map_or(0, Vec::capacity)))
    }

    /// The container the stream was read from.
    #[must_use]
    pub fn container(&self) -> VideoContainer {
        self.container
    }

    /// Every sample in presentation order. Frame N is `samples()[N]`.
    #[must_use]
    pub fn samples(&self) -> &[Sample] {
        &self.samples
    }

    /// Ticks per second of [`Sample::pts`]. None for a bare elementary
    /// stream, which carries no presentation times.
    #[must_use]
    pub fn timescale(&self) -> Option<NonZeroU32> {
        self.timescale
    }

    /// The decoder configuration.
    #[must_use]
    pub fn codec_config(&self) -> &CodecConfig {
        &self.config
    }

    /// The bytes of one sample. A transport stream's samples lie in the
    /// elementary stream reassembled from its packets, and every other
    /// container's lie in `input`, the bytes given to [`demux`].
    #[must_use]
    pub fn sample_data<'a>(&'a self, input: &'a [u8], sample: &Sample) -> Option<&'a [u8]> {
        self.reassembled
            .as_deref()
            .unwrap_or(input)
            .get(sample.range.clone())
    }
}

/// Why a stream was not demuxed. Every refusal names its reason.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VideoError {
    /// The bytes open no container this build reads.
    UnknownContainer,
    /// The container's stream is not the codec the transfer syntax names.
    CodecMismatch {
        /// The codec the transfer syntax names.
        expected: VideoCodec,
        /// The codec the container holds.
        found: VideoCodec,
    },
    /// The container holds no video stream.
    NoVideoStream,
    /// A structure ends before its declared length.
    Truncated {
        /// The structure that ends early.
        structure: &'static str,
    },
    /// A structure's fields contradict the specification or each other.
    Malformed {
        /// The structure.
        structure: &'static str,
        /// What is wrong with it.
        reason: &'static str,
    },
    /// A legal feature this demuxer does not read.
    Unsupported {
        /// The feature.
        feature: &'static str,
    },
    /// More samples than PS3.5 8.2.7's limit of 2^31 - 1 frames.
    TooManySamples,
    /// More samples than the table allocation bound of `MAX_TABLE_SAMPLES`,
    /// which a constant sample size cannot justify.
    SampleTableTooLarge,
    /// Two samples share one presentation time, so their order is unknown.
    DuplicatePresentationTime {
        /// The shared presentation time.
        pts: i64,
    },
    /// A transport stream access unit has no PTS of its own.
    MissingTimestamp {
        /// The access unit's position in decode order.
        decode_index: usize,
    },
    /// The stream holds no displayable sample.
    Empty,
}

impl fmt::Display for VideoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownContainer => write!(
                f,
                "the video is in no container this build reads, which are MP4, MPEG-2 transport \
                 stream, MPEG-2 program stream, a bare MPEG-2 PES stream, an H.264 or HEVC Annex \
                 B stream and an MPEG-2 elementary stream"
            ),
            Self::CodecMismatch { expected, found } => write!(
                f,
                "the transfer syntax names {} video but the stream is {}",
                codec_name(*expected),
                codec_name(*found)
            ),
            Self::NoVideoStream => write!(f, "the container holds no video stream"),
            Self::Truncated { structure } => write!(f, "the {structure} ends early"),
            Self::Malformed { structure, reason } => {
                write!(f, "the {structure} does not parse: {reason}")
            }
            Self::Unsupported { feature } => write!(f, "{feature} is not read by this build"),
            Self::TooManySamples => {
                write!(
                    f,
                    "the stream has more than 2^31 - 1 frames, the PS3.5 8.2.7 limit"
                )
            }
            Self::SampleTableTooLarge => write!(
                f,
                "the sample table declares more than {MAX_TABLE_SAMPLES} samples, past \
                 what this build builds a table for"
            ),
            Self::DuplicatePresentationTime { pts } => write!(
                f,
                "two samples share the presentation time {pts}, so their order is unknown"
            ),
            Self::MissingTimestamp { decode_index } => write!(
                f,
                "access unit {decode_index} in decode order has no presentation time stamp"
            ),
            Self::Empty => write!(f, "the stream holds no frame"),
        }
    }
}

impl VideoError {
    /// The structure a [`Self::Truncated`] or [`Self::Malformed`] refusal
    /// named, for a caller that routes refusals by structure. Every other
    /// variant names the container or the stream instead.
    #[must_use]
    pub const fn structure_name(&self) -> &'static str {
        match self {
            Self::Truncated { structure } | Self::Malformed { structure, .. } => structure,
            Self::UnknownContainer => "container",
            Self::CodecMismatch { .. } | Self::NoVideoStream | Self::Empty => "stream",
            Self::Unsupported { feature } => feature,
            Self::TooManySamples | Self::SampleTableTooLarge => "sample table",
            Self::DuplicatePresentationTime { .. } | Self::MissingTimestamp { .. } => {
                "presentation times"
            }
        }
    }
}

impl Error for VideoError {}

fn codec_name(codec: VideoCodec) -> &'static str {
    match codec {
        VideoCodec::Mpeg2 => "MPEG-2",
        VideoCodec::H264 => "H.264",
        VideoCodec::H265 => "HEVC",
    }
}

/// The video codec a transfer syntax UID names, PS3.6 Table A-1.
///
/// `None` for every UID outside the sixteen video ones, so a caller can gate
/// the stream route on this one mapping. The registry's own membership check
/// delegates here, so this table and [`crate::KNOWN_TRANSFER_SYNTAXES`]
/// cannot disagree inside this crate.
///
/// ```text
/// 100  and 100.1  MPEG2 MP@ML            -> Mpeg2
/// 101  and 101.1  MPEG2 MP@HL            -> Mpeg2
/// 102  to 106     five H.264 profiles    -> H264
/// 102.1 to 106.1  their fragmentable forms -> H264
/// 107             HEVC Main              -> H265
/// 108             HEVC Main 10           -> H265
/// ```
#[must_use]
pub fn codec_for_transfer_syntax(uid: &str) -> Option<VideoCodec> {
    match uid {
        "1.2.840.10008.1.2.4.100"
        | "1.2.840.10008.1.2.4.100.1"
        | "1.2.840.10008.1.2.4.101"
        | "1.2.840.10008.1.2.4.101.1" => Some(VideoCodec::Mpeg2),
        "1.2.840.10008.1.2.4.102"
        | "1.2.840.10008.1.2.4.102.1"
        | "1.2.840.10008.1.2.4.103"
        | "1.2.840.10008.1.2.4.103.1"
        | "1.2.840.10008.1.2.4.104"
        | "1.2.840.10008.1.2.4.104.1"
        | "1.2.840.10008.1.2.4.105"
        | "1.2.840.10008.1.2.4.105.1"
        | "1.2.840.10008.1.2.4.106"
        | "1.2.840.10008.1.2.4.106.1" => Some(VideoCodec::H264),
        "1.2.840.10008.1.2.4.107" | "1.2.840.10008.1.2.4.108" => Some(VideoCodec::H265),
        _ => None,
    }
}

/// What one sample's own NAL units carry, for the bridge's start-point and
/// seek decisions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SampleHead {
    /// Whether a decode may start at this sample: an H.264 IDR, nal_unit_type
    /// 5, or an HEVC IRAP picture, 16 to 23. A CRA is a start whose RASL
    /// leading pictures the decoder drops. This is the stream's own fact and
    /// not the container's `stss`.
    pub starts_decode: bool,
    /// Whether the sample carries the full set of its codec's parameter sets
    /// before its picture: an H.264 SPS, 7, and a PPS, 8, or an HEVC VPS, 32,
    /// an SPS, 33, and a PPS, 34. A decoder configured without a
    /// `description` record needs every one of them in the sample a decode
    /// starts at, so a sample carrying only some of them is not one.
    pub parameter_sets: bool,
    /// Whether the picture is an HEVC RASL leading picture, RASL_N 8 or
    /// RASL_R 9, which references pictures before its associated IRAP and is
    /// dropped by a decode that starts at that IRAP.
    pub rasl_leading: bool,
    /// Whether the picture is an HEVC CRA, CRA_NUT 21. A CRA that does not
    /// start the decode keeps its RASL pictures decodable, and one that does
    /// drops them. A BLA, 16 to 18, drops them wherever the decode started.
    pub cra: bool,
}

/// Scan one sample's NAL units for its picture type and its parameter sets.
///
/// A sample is one access unit, so its first VCL NAL unit decides the
/// picture: H.264 Table 7-1 types 1 to 5 and HEVC Table 7.1 types 0 to 31
/// are VCL, and the slices of one picture carry the same IDR-ness. The scan
/// stops there, so a parameter set after the picture is not one a start
/// could use.
///
/// Rec. ITU-T H.264 (08/2024) Table 7-1 and Rec. ITU-T H.265 (07/2024)
/// Table 7.1.
#[must_use]
pub fn sample_head(sample: &[u8], codec: VideoCodec, format: SampleFormat) -> SampleHead {
    let mut head = SampleHead {
        starts_decode: false,
        parameter_sets: false,
        rasl_leading: false,
        cra: false,
    };
    if codec == VideoCodec::Mpeg2 {
        // MPEG-2 has no NAL units. Its samples are judged by the access
        // unit splitter, so no caller scans one.
        return head;
    }
    // Which parameter sets precede the picture: VPS, SPS and PPS.
    let mut seen = [false; 3];
    for nal in nal_units(sample, format) {
        let (kind, is_vcl) = match codec {
            // The header byte is nal_unit_type in its low five bits, and 1
            // to 5 are the VCL types, 5 the IDR.
            VideoCodec::H264 => {
                let kind = nal.first().copied().unwrap_or(0) & 0x1F;
                (u16::from(kind), (1..=5).contains(&kind))
            }
            // The type is the low six bits after the forbidden bit, and 0
            // to 31 are VCL.
            VideoCodec::H265 => {
                let kind = (u16::from(nal.first().copied().unwrap_or(0)) >> 1) & 0x3F;
                (kind, kind <= 31)
            }
            VideoCodec::Mpeg2 => unreachable!("returned above"),
        };
        if is_vcl {
            head.starts_decode = match codec {
                VideoCodec::H264 => kind == 5,
                // 16 to 23 are BLA_W_LP to RSV_IRAP_VCL23, the IRAP set
                // whose CRA members drop their RASL leading pictures.
                VideoCodec::H265 => (16..=23).contains(&kind),
                VideoCodec::Mpeg2 => false,
            };
            if codec == VideoCodec::H265 {
                head.rasl_leading = kind == 8 || kind == 9;
                head.cra = kind == 21;
            }
            break;
        }
        let slot = match (codec, kind) {
            (VideoCodec::H265, 32) => seen.get_mut(0),
            (VideoCodec::H264, 7) | (VideoCodec::H265, 33) => seen.get_mut(1),
            (VideoCodec::H264, 8) | (VideoCodec::H265, 34) => seen.get_mut(2),
            _ => None,
        };
        if let Some(slot) = slot {
            *slot = true;
        }
    }
    // H.264 has no VPS, so its full set is the SPS and the PPS.
    let [vps, sps, pps] = seen;
    head.parameter_sets = sps && pps && (codec == VideoCodec::H264 || vps);
    head
}

/// The first VCL NAL unit of one sample, the picture the sample is judged
/// by: H.264 Table 7-1 types 1 to 5 and HEVC Table 7.1 types 0 to 31.
pub(crate) fn first_vcl_nal(
    sample: &[u8],
    codec: VideoCodec,
    format: SampleFormat,
) -> Option<&[u8]> {
    for nal in nal_units(sample, format) {
        let is_vcl = match codec {
            VideoCodec::H264 => (1..=5).contains(&(nal.first().copied().unwrap_or(0) & 0x1F)),
            VideoCodec::H265 => ((u16::from(nal.first().copied().unwrap_or(0)) >> 1) & 0x3F) <= 31,
            VideoCodec::Mpeg2 => false,
        };
        if is_vcl {
            return Some(nal);
        }
    }
    None
}

/// The parameter set NAL units of one sample that precede its first VCL
/// one, R19: the in-band sets a decode starting at the sample activates
/// before its picture. The H.264 set types are Table 7-1's 7 and 8, the
/// HEVC ones Table 7-1's 32, 33 and 34, and the VCL types are the same ranges
/// [`first_vcl_nal`] reads.
pub(crate) fn leading_parameter_sets(
    sample: &[u8],
    codec: VideoCodec,
    format: SampleFormat,
) -> Vec<&[u8]> {
    let mut found = Vec::new();
    for nal in nal_units(sample, format) {
        let (kind, is_vcl) = match codec {
            VideoCodec::H264 => {
                let kind = nal.first().copied().unwrap_or(0) & 0x1F;
                (u16::from(kind), (1..=5).contains(&kind))
            }
            VideoCodec::H265 => {
                let kind = (u16::from(nal.first().copied().unwrap_or(0)) >> 1) & 0x3F;
                (kind, kind <= 31)
            }
            VideoCodec::Mpeg2 => return found,
        };
        if is_vcl {
            return found;
        }
        if matches!(
            (codec, kind),
            (VideoCodec::H264, 7)
                | (VideoCodec::H264, 8)
                | (VideoCodec::H265, 32)
                | (VideoCodec::H265, 33)
                | (VideoCodec::H265, 34)
        ) {
            found.push(nal);
        }
    }
    found
}

/// The NAL units of one sample, in stream order, without copying.
fn nal_units(sample: &[u8], format: SampleFormat) -> Box<dyn Iterator<Item = &'_ [u8]> + '_> {
    match format {
        SampleFormat::LengthPrefixed { length_size } => Box::new(LengthPrefixedUnits {
            sample,
            length_size: usize::from(length_size),
            position: 0,
        }),
        SampleFormat::StartCodes => Box::new(StartCodeUnits {
            sample,
            position: 0,
        }),
    }
}

/// The length-prefixed NAL units of an MP4 sample, each a big-endian
/// `length_size` byte count followed by its bytes.
struct LengthPrefixedUnits<'a> {
    sample: &'a [u8],
    length_size: usize,
    position: usize,
}

impl<'a> Iterator for LengthPrefixedUnits<'a> {
    type Item = &'a [u8];

    fn next(&mut self) -> Option<&'a [u8]> {
        if self.length_size == 0 {
            return None;
        }
        let count = self.position.checked_add(self.length_size)?;
        let length_bytes = self.sample.get(self.position..count)?;
        let mut length = 0_usize;
        for byte in length_bytes {
            length = length.checked_mul(256)?.checked_add(usize::from(*byte))?;
        }
        self.position = count;
        let end = self.position.checked_add(length)?;
        let nal = self.sample.get(self.position..end)?;
        self.position = end;
        Some(nal)
    }
}

/// The start code prefixed NAL units of an Annex B sample. Each unit runs
/// from the byte after its 0x000001 to the zeros before the next start
/// code, which belong to that code's prefix, so a four byte code stays one.
struct StartCodeUnits<'a> {
    sample: &'a [u8],
    position: usize,
}

impl<'a> Iterator for StartCodeUnits<'a> {
    type Item = &'a [u8];

    fn next(&mut self) -> Option<&'a [u8]> {
        let rest = self.sample.get(self.position..)?;
        let start = rest.windows(3).position(|three| three == [0, 0, 1])?;
        let payload = self.position + start + 3;
        let after = self.sample.get(payload..)?;
        let next = after.windows(3).position(|three| three == [0, 0, 1]);
        let end = match next {
            Some(at) => {
                // The zeros of the next start code belong to its prefix,
                // so the unit ends before them.
                let leading = after
                    .get(..at)?
                    .iter()
                    .rev()
                    .take_while(|b| **b == 0)
                    .count();
                payload + at - leading
            }
            None => self.sample.len(),
        };
        self.position = end;
        self.sample.get(payload..end)
    }
}

/// Demux one video stream into its sample table.
///
/// # Errors
///
/// Returns [`VideoError`] naming why the stream was not demuxed.
pub fn demux(input: &[u8], codec: VideoCodec) -> Result<SampleTable, VideoError> {
    match detect(input, codec)? {
        VideoContainer::Mp4 => mp4::demux(input, codec),
        VideoContainer::MpegTs => ts::demux(input, codec),
        VideoContainer::ProgramStream => ps::demux(input, codec),
        VideoContainer::BarePes => pes::demux(input, codec),
        container => annexb::demux(input, codec, container),
    }
}

/// Box types that open an MP4 file in practice: the file type box, the
/// movie and media data boxes, and the free space and extension boxes a
/// writer may put first.
const MP4_FIRST_BOXES: [&[u8; 4]; 9] = [
    b"ftyp", b"moov", b"mdat", b"free", b"skip", b"wide", b"pdin", b"uuid", b"styp",
];

/// Start code values after 0x000001 that belong to the systems layer, Rec.
/// ITU-T H.262 (02/2000) Table 6-1 "system start codes" and Rec. ITU-T H.222.0
/// (08/2023) Table 2-22: MPEG_program_end_code 0xB9, pack_start_code 0xBA
/// and system_header_start_code 0xBB open a program stream, and 0xBC and up
/// are PES stream_id values.
const PROGRAM_END: u8 = 0xB9;
const PACK_START: u8 = 0xBA;
const SYSTEM_HEADER: u8 = 0xBB;
const FIRST_STREAM_ID: u8 = 0xBC;
/// Rec. ITU-T H.262 (02/2000) Table 6-1, sequence_header_code, the first
/// start code of a video sequence by 6.2.2.
const SEQUENCE_HEADER: u8 = 0xB3;

fn detect(input: &[u8], codec: VideoCodec) -> Result<VideoContainer, VideoError> {
    if input
        .get(4..8)
        .is_some_and(|kind| MP4_FIRST_BOXES.iter().any(|first| first.as_slice() == kind))
    {
        return Ok(VideoContainer::Mp4);
    }
    // Rec. ITU-T H.222.0 (08/2023) 2.4.3.2: every packet opens with
    // sync_byte 0x47, so the first two packets do.
    if input.first() == Some(&ts::SYNC_BYTE)
        && input.len() >= ts::PACKET
        && (input.len() == ts::PACKET || input.get(ts::PACKET) == Some(&ts::SYNC_BYTE))
    {
        return Ok(VideoContainer::MpegTs);
    }
    // A start code stream opens with zero bytes and 0x01, at least two zeros.
    let zeros = input.iter().take_while(|byte| **byte == 0).count();
    if zeros < 2 || input.get(zeros) != Some(&1) {
        return Err(VideoError::UnknownContainer);
    }
    let value = *input.get(zeros + 1).ok_or(VideoError::UnknownContainer)?;
    match value {
        PACK_START | SYSTEM_HEADER => Ok(VideoContainer::ProgramStream),
        PROGRAM_END => Err(VideoError::Malformed {
            structure: "program stream",
            reason: "the stream opens with an MPEG_program_end_code",
        }),
        FIRST_STREAM_ID..=0xFF => Ok(VideoContainer::BarePes),
        SEQUENCE_HEADER if codec == VideoCodec::Mpeg2 => Ok(VideoContainer::Mpeg2Es),
        SEQUENCE_HEADER => Err(VideoError::CodecMismatch {
            expected: codec,
            found: VideoCodec::Mpeg2,
        }),
        // Rec. ITU-T H.264 (08/2024) 7.3.1 and Rec. ITU-T H.265 (07/2024)
        // 7.3.1.2: a NAL unit header opens with forbidden_zero_bit 0.
        header if header & 0x80 == 0 && codec != VideoCodec::Mpeg2 => Ok(VideoContainer::AnnexB),
        _ => Err(VideoError::UnknownContainer),
    }
}

#[cfg(test)]
mod heap_ownership_tests {
    use super::*;

    #[test]
    fn table_heap_bytes_counts_owned_capacity_including_empty_spares() -> Result<(), String> {
        let stream = include_bytes!("../../tests/fixtures/video/identity/identity.mp4");
        let mut table = demux(stream, VideoCodec::H264).map_err(|e| format!("{e:?}"))?;
        table
            .samples
            .try_reserve_exact(17)
            .map_err(|e| e.to_string())?;
        table.reassembled = Some(Vec::with_capacity(23));
        table.config.codec_string = Some(String::with_capacity(31));
        table.config.description = Some(Vec::with_capacity(41));
        let expected = table.samples.capacity() * size_of::<Sample>()
            + table.reassembled.as_ref().map_or(0, Vec::capacity)
            + table
                .config
                .codec_string
                .as_ref()
                .map_or(0, String::capacity)
            + table.config.description.as_ref().map_or(0, Vec::capacity);
        assert_eq!(table.heap_bytes(), Some(expected));
        assert!(expected > std::mem::size_of_val(table.samples()) + 23 + 31 + 41);
        Ok(())
    }
}
