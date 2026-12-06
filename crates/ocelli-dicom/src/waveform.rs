//! The bounded native waveform reader, DICOM PS3.3 C.10.9.
//!
//! F-265 Scope1. This module reads exactly one multiplex group of a
//! little-endian or big-endian SS 16-bit waveform storage instance into a
//! calibrated channel-major record, refusing by name everywhere the standard
//! or the approved design plan does not let it guess. The approved policy
//! lives in `.claude/plans/F-265-design.md`; this file follows it rather than
//! restating it. No patient attribute is read and no attribute value is ever
//! copied into an error.
//!
//! Word order is not swapped here. dicom-rs decodes OW values into native
//! `u16` in the transfer syntax's own order (dicom-parser 0.10.0
//! `stateful/decode.rs` dispatches `VR::OW` to `read_value_us`), so the
//! reader consumes the already-native words. OB 16-bit data is byte-identical
//! to OW under a little-endian syntax and reads the same way. OB 16-bit under
//! a big-endian syntax is refused, because PS3.5 6.2 defines OB as an
//! octet-stream insensitive to byte ordering, so the word order of 16-bit
//! samples in a big-endian data set is undefined by the standard.

use std::borrow::Cow;
use std::io::{self, Write};
use std::num::NonZeroU32;

use dicom_core::{DicomValue, PrimitiveValue, Tag};
use dicom_object::{DefaultDicomObject, InMemDicomObject};

use crate::parse::DispatchPath;

mod projection;
#[doc(hidden)]
pub use projection::{ProjectedWaveform, project_waveform};

const TAG_WAVEFORM_SEQUENCE: Tag = Tag(0x5400, 0x0100);
const TAG_NUMBER_OF_CHANNELS: Tag = Tag(0x003A, 0x0005);
const TAG_NUMBER_OF_SAMPLES: Tag = Tag(0x003A, 0x0010);
const TAG_SAMPLING_FREQUENCY: Tag = Tag(0x003A, 0x001A);
const TAG_MULTIPLEX_GROUP_LABEL: Tag = Tag(0x003A, 0x0020);
const TAG_CHANNEL_DEFINITION: Tag = Tag(0x003A, 0x0200);
const TAG_CHANNEL_LABEL: Tag = Tag(0x003A, 0x0203);
const TAG_CHANNEL_STATUS: Tag = Tag(0x003A, 0x0205);
const TAG_CHANNEL_SOURCE: Tag = Tag(0x003A, 0x0208);
const TAG_CODE_VALUE: Tag = Tag(0x0008, 0x0100);
const TAG_CHANNEL_SENSITIVITY: Tag = Tag(0x003A, 0x0210);
const TAG_SENSITIVITY_UNITS: Tag = Tag(0x003A, 0x0211);
const TAG_SENSITIVITY_CORRECTION: Tag = Tag(0x003A, 0x0212);
const TAG_CHANNEL_BASELINE: Tag = Tag(0x003A, 0x0213);
const TAG_TIME_SKEW: Tag = Tag(0x003A, 0x0214);
const TAG_SAMPLE_SKEW: Tag = Tag(0x003A, 0x0215);
const TAG_CHANNEL_OFFSET: Tag = Tag(0x003A, 0x0218);
const TAG_BITS_STORED: Tag = Tag(0x003A, 0x021A);
const TAG_BITS_ALLOCATED: Tag = Tag(0x5400, 0x1004);
const TAG_SAMPLE_INTERPRETATION: Tag = Tag(0x5400, 0x1006);
const TAG_PADDING_VALUE: Tag = Tag(0x5400, 0x100A);
const TAG_WAVEFORM_DATA: Tag = Tag(0x5400, 0x1010);
const TAG_DISPLAY_SCALE: Tag = Tag(0x003A, 0x0230);
const TAG_SOP_CLASS: Tag = Tag(0x0008, 0x0016);

/// The display path's five admitted storage classes, the exact set
/// cornerstone3D 5.8.2's `isEcgInstance` admits
/// (`metadata/dist/esm/displayset/isEcgInstance.js` lines 1 to 7).
const ADMITTED_CLASSES: [&str; 5] = [
    "1.2.840.10008.5.1.4.1.1.9.1.1",
    "1.2.840.10008.5.1.4.1.1.9.1.2",
    "1.2.840.10008.5.1.4.1.1.9.1.3",
    "1.2.840.10008.5.1.4.1.1.9.2.1",
    "1.2.840.10008.5.1.4.1.1.9.3.1",
];

/// The reviewed waveform storage class set, transcribed from
/// `packages/core/src/tid2010.ts` lines 176 to 191, that file and range being
/// the source of record. Sixteen 9.x classes. Ultrasound Waveform Storage
/// (601.5) is not in the reviewed set, so such an instance is not offered the
/// waveform route at all.
const REVIEWED_WAVEFORM_CLASSES: [&str; 16] = [
    "1.2.840.10008.5.1.4.1.1.9.1.1",
    "1.2.840.10008.5.1.4.1.1.9.1.2",
    "1.2.840.10008.5.1.4.1.1.9.1.3",
    "1.2.840.10008.5.1.4.1.1.9.1.4",
    "1.2.840.10008.5.1.4.1.1.9.2.1",
    "1.2.840.10008.5.1.4.1.1.9.3.1",
    "1.2.840.10008.5.1.4.1.1.9.4.1",
    "1.2.840.10008.5.1.4.1.1.9.4.2",
    "1.2.840.10008.5.1.4.1.1.9.5.1",
    "1.2.840.10008.5.1.4.1.1.9.6.1",
    "1.2.840.10008.5.1.4.1.1.9.6.2",
    "1.2.840.10008.5.1.4.1.1.9.7.1",
    "1.2.840.10008.5.1.4.1.1.9.7.2",
    "1.2.840.10008.5.1.4.1.1.9.7.3",
    "1.2.840.10008.5.1.4.1.1.9.7.4",
    "1.2.840.10008.5.1.4.1.1.9.8.1",
];

/// The total-samples bound of the approved design plan, `channels * samples`
/// across the one admitted group. A design-plan value, not a quiet constant.
pub const WAVEFORM_MAX_SAMPLES: u64 = 4_194_304;

/// The approved waveform record's metadata, the Rust twin of the WFM1 header
/// fields (F-265 design, the WFM1 record item).
#[derive(Clone, Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WaveformHeader {
    /// Sampling Frequency (003A,001A), hertz.
    pub sampling_frequency: f64,
    /// Number of Waveform Samples (003A,0010), per channel.
    pub samples: u32,
    /// Multiplex Group Label (003A,0020).
    pub multiplex_group_label: String,
    /// Waveform Sample Interpretation (5400,1006). Scope1 reads only SS.
    pub sample_interpretation: String,
    /// Waveform Bits Allocated (5400,1004).
    pub bits_allocated: u16,
    /// Waveform Data Display Scale (003A,0230), mm per second, when the file
    /// names one.
    pub display_scale_mm_per_s: Option<f64>,
    /// Waveform Padding Value (5400,100A) as the raw sample word, when the
    /// element is present.
    pub padding_value: Option<u16>,
    /// One entry per Channel Definition Sequence item, in file order.
    pub channels: Vec<WaveformChannel>,
}

/// One channel's metadata.
///
/// Samples are not carried here. The record's samples are one channel-major
/// vector on [`Waveform`], so the calibrated signal is stored exactly once.
#[derive(Clone, Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WaveformChannel {
    /// Channel Label (003A,0203), falling back per the approved label order.
    pub label: String,
    /// The UCUM code value of the calibrated unit, empty when the channel is
    /// carried raw.
    pub unit: String,
    /// The channel's skew plus Channel Offset (003A,0218), seconds.
    pub time_offset_seconds: f64,
    /// Channel Status (003A,0205) values joined, when the element is present.
    pub status: Option<String>,
}

/// One admitted multiplex group's calibrated waveform.
#[derive(Clone, Debug)]
pub struct Waveform {
    header: WaveformHeader,
    /// Calibrated samples, channel-major. Channel `c`'s sample `s` is
    /// `samples[c * header.samples + s]`. NaN is reserved for padding.
    samples: Vec<f32>,
}

impl Waveform {
    pub(crate) const fn new(header: WaveformHeader, samples: Vec<f32>) -> Self {
        Self { header, samples }
    }

    /// The record's metadata.
    #[must_use]
    pub const fn header(&self) -> &WaveformHeader {
        &self.header
    }

    /// The calibrated samples, channel-major.
    #[must_use]
    pub fn samples(&self) -> &[f32] {
        &self.samples
    }
}

/// The shared native and decode-build WFM1 writer (F-265 Scope2).
///
/// Calibrated channel-major samples are borrowed unchanged. A local caller
/// supplies `None`. A decode caller supplies its actual positive parse count,
/// never a counter invented by this serializer. Header bytes, including UTF-8
/// and JSON escapes, are bounded before output allocation.
///
/// # Errors
/// Returns [`WaveformError::Record`] for a framing, header or allocation failure.
pub fn write_waveform_record(
    waveform: &Waveform,
    parse_count: Option<NonZeroU32>,
) -> Result<Vec<u8>, WaveformError> {
    const HEADER_LIMIT: usize = 65_536;
    #[derive(serde::Serialize)]
    #[serde(rename_all = "camelCase")]
    struct RecordHeader<'a> {
        #[serde(flatten)]
        header: &'a WaveformHeader,
        #[serde(skip_serializing_if = "Option::is_none")]
        parse_count: Option<NonZeroU32>,
    }
    // serde writes incrementally. No attacker-sized intermediate JSON string
    // or second full sample vector precedes the record bound check.
    struct HeaderBytes(Vec<u8>);
    impl Write for HeaderBytes {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            if bytes.len() > HEADER_LIMIT - self.0.len() {
                return Err(io::Error::other("waveform header exceeds the record bound"));
            }
            self.0.extend_from_slice(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    let mut header = HeaderBytes(Vec::new());
    header
        .0
        .try_reserve_exact(HEADER_LIMIT)
        .map_err(|_| WaveformError::Record)?;
    serde_json::to_writer(
        &mut header,
        &RecordHeader {
            header: waveform.header(),
            parse_count,
        },
    )
    .map_err(|_| WaveformError::Record)?;
    let padded = header.0.len().checked_add(3).ok_or(WaveformError::Record)? & !3;
    if padded > HEADER_LIMIT {
        return Err(WaveformError::Record);
    }
    let sample_count = waveform
        .header()
        .channels
        .len()
        .checked_mul(usize::try_from(waveform.header().samples).map_err(|_| WaveformError::Record)?)
        .ok_or(WaveformError::Record)?;
    if sample_count == 0
        || sample_count != waveform.samples().len()
        || u64::try_from(sample_count).map_err(|_| WaveformError::Record)? > WAVEFORM_MAX_SAMPLES
    {
        return Err(WaveformError::Record);
    }
    let payload = sample_count.checked_mul(4).ok_or(WaveformError::Record)?;
    let total = 8_usize
        .checked_add(padded)
        .and_then(|n| n.checked_add(payload))
        .ok_or(WaveformError::Record)?;
    let header_length = u32::try_from(padded).map_err(|_| WaveformError::Record)?;
    let mut output = Vec::new();
    output
        .try_reserve_exact(total)
        .map_err(|_| WaveformError::Record)?;
    output.extend_from_slice(b"WFM1");
    output.extend_from_slice(&header_length.to_le_bytes());
    output.extend_from_slice(&header.0);
    output.resize(8 + padded, b' ');
    for sample in waveform.samples() {
        output.extend_from_slice(&sample.to_le_bytes());
    }
    Ok(output)
}

/// The reader's stable refusal vocabulary, the `waveform-` code family of the
/// approved design plan, in the viewer's lowercase hyphenated style.
///
/// Every variant carries only counts, tags, and VR evidence. No attribute
/// value, instance identifier, or input byte is ever retained, so an error
/// can be reported without patient content.
///
/// The one variant that names an attribute value is
/// [`WaveformError::UnsupportedClass`], which carries only the public storage
/// SOP Class UID, never patient or instance identifiers.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum WaveformError {
    /// The WFM1 header or framing cannot be represented within its bounds.
    #[error("waveform-record: the record header or framing cannot be written")]
    Record,
    /// The SOP Class is a reviewed waveform storage class the display path
    /// does not admit. The message names the public class UID.
    #[error("waveform-class: the storage SOP Class is not admitted to the display path ({0})")]
    UnsupportedClass(&'static str),
    /// The SOP Class is not a waveform storage class at all.
    #[error("waveform-class: the SOP Class is not a waveform storage class")]
    NotWaveformStorage,
    /// The Waveform Sequence holds zero or more than one item.
    #[error("waveform-groups: the Waveform Sequence holds {0} items, one is required")]
    Groups(usize),
    /// The interpretation is not SS 16-bit, or Waveform Bits Allocated is not
    /// 16, or the Waveform Data VR cannot be read for the syntax.
    #[error("waveform-interpretation: the sample form is not SS with 16 bits allocated")]
    Interpretation,
    /// The Channel Definition Sequence item count differs from Number of
    /// Waveform Channels.
    #[error(
        "waveform-channels: the Channel Definition item count does not match the declared channel count"
    )]
    Channels {
        /// The declared Number of Waveform Channels.
        declared: u16,
        /// The Channel Definition Sequence's actual item count.
        actual: usize,
    },
    /// Number of Waveform Channels is absent, zero, or not a readable count.
    #[error("waveform-count: the channel or sample count is absent, zero, or unreadable")]
    Count,
    /// The total samples exceed the design plan's bound.
    #[error("waveform-too-large: the total samples exceed the record bound")]
    TooLarge {
        /// The declared total samples, channels times samples.
        total: u64,
    },
    /// Waveform Data is shorter than the declared sample count requires.
    #[error("waveform-truncated: Waveform Data is shorter than the declared sample count requires")]
    Truncated {
        /// The required byte length, two per 16-bit sample.
        required: u64,
        /// The actual byte length.
        actual: u64,
    },
    /// Waveform Data is longer than the declared sample count requires.
    #[error("waveform-extra: Waveform Data is longer than the declared sample count requires")]
    Extra {
        /// The required byte length, two per 16-bit sample.
        required: u64,
        /// The actual byte length.
        actual: u64,
    },
    /// Sampling Frequency is absent, unreadable, non-positive or non-finite,
    /// or the sample interval, duration or a sample time it produces is not
    /// a finite usable value.
    #[error(
        "waveform-frequency: the sampling frequency or the time axis it produces is not usable"
    )]
    Frequency,
    /// A per-channel time sum, skew conversion, or final sample time is not
    /// finite.
    #[error("waveform-skew: a channel time axis value is not finite")]
    Skew,
    /// A channel's Waveform Bits Stored is outside `1 ..= 16`.
    #[error("waveform-bits-stored: Waveform Bits Stored is outside 1 to 16")]
    BitsStored,
    /// A sample's bits above Bits Stored are not the sign extension of the
    /// value, per C.10.9.1.7. A raw word equal to the Waveform Padding Value
    /// is exempt, compared first.
    #[error("waveform-sign-bits: a sample's upper bits are not the sign extension of its value")]
    SignBits,
    /// A required calibration attribute is absent, or a present calibration
    /// value is non-finite, or a calibrated result cannot remain a finite
    /// f32. There is no quiet default.
    #[error(
        "waveform-calibration: the channel calibration is incomplete, non-finite, or out of the f32 range"
    )]
    Calibration,
    /// Both Channel Time Skew and Channel Sample Skew are present.
    #[error("waveform-skew: both skew forms are present, one is required")]
    SkewConflict,
    /// Waveform Data is OB 16-bit under a big-endian transfer syntax, where
    /// PS3.5 6.2 defines the word order of 16-bit samples as undefined.
    #[error("waveform-vr: Waveform Data is OB under a big-endian transfer syntax")]
    ObBigEndian,
    /// Waveform Data or another sample-sized element does not carry the value
    /// form the declared sample form requires.
    #[error("waveform-interpretation: Waveform Data does not carry the declared sample form")]
    SampleForm,
    /// The Waveform Sequence or a channel definition is not a sequence.
    #[error("waveform-groups: the Waveform Sequence or Channel Definition is not a sequence")]
    NotSequence,
    /// Waveform Bits Allocated is absent or unreadable.
    #[error("waveform-count: Waveform Bits Allocated is absent or unreadable")]
    BitsAllocated,
    /// The Waveform Sample Interpretation code is absent or unreadable.
    #[error("waveform-interpretation: Waveform Sample Interpretation is absent or unreadable")]
    InterpretationCode,
}

impl WaveformError {
    /// The stable lowercase hyphenated refusal code, the `waveform-` family
    /// the shell switches on. The message is for humans and may change, the
    /// code is the contract.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::Record => "waveform-record",
            Self::UnsupportedClass(_) | Self::NotWaveformStorage => "waveform-class",
            Self::Groups(_) | Self::NotSequence => "waveform-groups",
            Self::Interpretation | Self::SampleForm | Self::InterpretationCode => {
                "waveform-interpretation"
            }
            Self::Channels { .. } => "waveform-channels",
            Self::Count | Self::BitsAllocated => "waveform-count",
            Self::TooLarge { .. } => "waveform-too-large",
            Self::Truncated { .. } => "waveform-truncated",
            Self::Extra { .. } => "waveform-extra",
            Self::Frequency => "waveform-frequency",
            Self::Skew => "waveform-skew",
            Self::BitsStored => "waveform-bits-stored",
            Self::SignBits => "waveform-sign-bits",
            Self::Calibration => "waveform-calibration",
            Self::SkewConflict => "waveform-skew",
            Self::ObBigEndian => "waveform-vr",
        }
    }
}

/// Whether the SOP Class UID is in the reviewed waveform storage class set,
/// `packages/core/src/tid2010.ts` lines 176 to 191 being the source of
/// record. Sixteen classes. Ultrasound Waveform Storage (601.5) is not in
/// the reviewed set.
#[must_use]
pub fn is_waveform_storage(sop_class_uid: &str) -> bool {
    REVIEWED_WAVEFORM_CLASSES.contains(&sop_class_uid)
}

/// Whether the SOP Class is one of the five classes the display path admits.
fn is_admitted(sop_class_uid: &str) -> bool {
    ADMITTED_CLASSES.contains(&sop_class_uid)
}

/// The static class UID as a `&'static str`, for the one error variant that
/// names it. The array form makes the lifetime honest without copying.
fn static_class(uid: &str) -> Option<&'static str> {
    REVIEWED_WAVEFORM_CLASSES
        .iter()
        .copied()
        .find(|class| *class == uid)
}

/// Read one waveform multiplex group from a parsed object.
///
/// The reader refuses before it reads values, per the approved strictness
/// line: counts, lengths, the sample form, calibration and the sign-bit rule
/// are strict, labels and units are tolerant. Refusal-first preserves no
/// partial output: any refusal returns before the record is constructed.
///
/// # Errors
///
/// Returns a [`WaveformError`] naming the cause, with the stable code from
/// [`WaveformError::code`].
pub fn read_waveform(object: &DefaultDicomObject) -> Result<Waveform, WaveformError> {
    read_projected_waveform(
        object,
        transfer_path(object) == Some(DispatchPath::ExplicitVrBigEndian),
    )
}

fn read_projected_waveform(
    object: &InMemDicomObject,
    big_endian: bool,
) -> Result<Waveform, WaveformError> {
    // The admission list is exactly the five display classes. A reviewed
    // class outside the five refuses by name. A UID that is not a waveform
    // storage class at all refuses too, so the caller can route on the code.
    check_waveform_class(object)?;

    // Exactly one Waveform Sequence item, PS3.3 C.10.9: one or more Items,
    // and this reader reads one multiplex group.
    let sequence = object
        .get(TAG_WAVEFORM_SEQUENCE)
        .ok_or(WaveformError::NotSequence)?;
    let DicomValue::Sequence(items) = sequence.value() else {
        return Err(WaveformError::NotSequence);
    };
    let items = items.items();
    if items.len() != 1 {
        return Err(WaveformError::Groups(items.len()));
    }
    let Some(group) = items.first() else {
        return Err(WaveformError::Groups(items.len()));
    };

    let plan = waveform_sizing(group)?;
    let definitions = waveform_definitions(group, plan.channels)?;

    // The sample words arrive already native, whatever the syntax's order.
    // This runs after channel-count validation. The little-endian OB
    // branch's bounded raw word vector is documented on `sample_words`.
    // Channel metadata and sample validation still follow this allocation.
    let words = sample_words(big_endian, group, plan.samples, plan.channels)?;

    // Optional scalars first, so the header can be built once the channels
    // succeed.
    let multiplex_group_label = match one_text(group, TAG_MULTIPLEX_GROUP_LABEL) {
        Some(label) => label.trim_matches(' ').to_owned(),
        None => String::new(),
    };
    // Waveform Data Display Scale (003A,0230) is a top-level module
    // attribute with FL VR, PS3.3 C.10.9 and the PS3.6 registry, so it is
    // read from the object, not from the multiplex group item, and as a
    // typed f32, not text. Absence stays optional.
    let display_scale_mm_per_s = object
        .get(TAG_DISPLAY_SCALE)
        .and_then(|element| one_f32(element.value()))
        .map(f64::from)
        .filter(|value| value.is_finite());
    let padding_value = read_padding_word(group).unwrap_or(None);

    // One pass per channel, every refusal before the record exists. The one
    // calibrated sample allocation, pre-sized from the checked total, is
    // cut into exactly one chunk per channel by the checked count. The
    // reader's only other sample-sized allocation is the little-endian OB
    // branch's bounded raw word vector documented on `sample_words`.
    let mut header_channels = Vec::with_capacity(definitions.len());
    let mut calibrated = vec![0.0_f32; usize::try_from(plan.total).unwrap_or(0)];
    let sample_count = usize::try_from(plan.samples).unwrap_or(0);
    let chunks = calibrated.chunks_exact_mut(sample_count);
    for ((index, definition), out) in definitions.iter().enumerate().zip(chunks) {
        let channel = read_channel(definition, index, plan, padding_value, &words, out)?;
        header_channels.push(channel);
    }

    let header = WaveformHeader {
        sampling_frequency: plan.frequency,
        samples: plan.samples,
        multiplex_group_label,
        sample_interpretation: "SS".to_owned(),
        bits_allocated: 16,
        display_scale_mm_per_s,
        padding_value,
        channels: header_channels,
    };
    Ok(Waveform::new(header, calibrated))
}

fn check_waveform_class(object: &InMemDicomObject) -> Result<(), WaveformError> {
    let sop_class_uid = sop_class_uid(object)?;
    if !is_waveform_storage(sop_class_uid) {
        return Err(WaveformError::NotWaveformStorage);
    }
    if !is_admitted(sop_class_uid) {
        return Err(WaveformError::UnsupportedClass(
            static_class(sop_class_uid).unwrap_or("1.2.840.10008.5.1.4.1.1.9"),
        ));
    }

    Ok(())
}

fn waveform_sizing(group: &InMemDicomObject) -> Result<ChannelPlan, WaveformError> {
    // Counts, before any allocation. Number of Waveform Samples is UL per
    // PS3.6, Number of Waveform Channels US. Both are Type 1, so absence
    // refuses; zero refuses as an unusable count.
    let channels = u32::from(read_u16(group, TAG_NUMBER_OF_CHANNELS).ok_or(WaveformError::Count)?);
    let samples = read_u32(group, TAG_NUMBER_OF_SAMPLES).ok_or(WaveformError::Count)?;
    if channels == 0 || samples == 0 {
        return Err(WaveformError::Count);
    }

    // The total declared samples, checked against the design plan's bound
    // before any data is examined and before any allocation.
    let total = checked_total(channels, samples)?;

    // Sampling Frequency is DS. Parsed, positive and finite, and the time
    // axis it must produce stays finite and usable. A frequency whose
    // reciprocal overflows the f64 range refuses here, before the per
    // channel time axis is built.
    let frequency_text = one_text(group, TAG_SAMPLING_FREQUENCY).ok_or(WaveformError::Frequency)?;
    let frequency = parse_decimal(frequency_text.as_str()).ok_or(WaveformError::Frequency)?;
    if !(frequency.is_finite() && frequency > 0.0) {
        return Err(WaveformError::Frequency);
    }
    let interval = 1.0 / frequency;
    if !interval.is_finite() {
        return Err(WaveformError::Frequency);
    }
    let duration = interval * f64::from(samples);
    if !duration.is_finite() {
        return Err(WaveformError::Frequency);
    }

    // The Waveform Bits Allocated and Waveform Sample Interpretation scalars
    // are at the group level, per Table C.10-9.
    let bits_allocated = read_u16(group, TAG_BITS_ALLOCATED).ok_or(WaveformError::BitsAllocated)?;
    let interpretation =
        one_text(group, TAG_SAMPLE_INTERPRETATION).ok_or(WaveformError::InterpretationCode)?;
    let interpretation = interpretation.trim_matches(' ').to_owned();
    // C.10.9.1.5, Table C.10-10, and the A.34.4.4.6 constraint the display
    // path enforces exactly: SS with 16 bits allocated, nothing else.
    if interpretation != "SS" || bits_allocated != 16 {
        return Err(WaveformError::Interpretation);
    }

    Ok(ChannelPlan {
        channels,
        frequency,
        interval,
        samples,
        total,
    })
}

fn waveform_definitions(
    group: &InMemDicomObject,
    channels: u32,
) -> Result<&[InMemDicomObject], WaveformError> {
    // The Channel Definition Sequence carries one item per channel. The
    // sequence shape and channel count are validated before Waveform Data
    // is materialized. Those refusals avoid the raw word copy.
    let definitions = group
        .get(TAG_CHANNEL_DEFINITION)
        .ok_or(WaveformError::NotSequence)?;
    let DicomValue::Sequence(definitions) = definitions.value() else {
        return Err(WaveformError::NotSequence);
    };
    let definitions = definitions.items();
    if definitions.len() != usize::try_from(channels).unwrap_or(0) {
        return Err(WaveformError::Channels {
            declared: u16::try_from(channels).unwrap_or(0),
            actual: definitions.len(),
        });
    }

    Ok(definitions)
}

/// Enforce the declared sample limit before any sample allocation.
fn checked_total(channels: u32, samples: u32) -> Result<u64, WaveformError> {
    let total = u64::from(channels) * u64::from(samples);
    if total > WAVEFORM_MAX_SAMPLES {
        return Err(WaveformError::TooLarge { total });
    }
    Ok(total)
}

/// Read the SOP Class UID, one UI value.
fn sop_class_uid(object: &InMemDicomObject) -> Result<&str, WaveformError> {
    let element = object
        .get(TAG_SOP_CLASS)
        .ok_or(WaveformError::NotWaveformStorage)?;
    one_str(element.value()).ok_or(WaveformError::NotWaveformStorage)
}

/// The Waveform Data words, already in native order.
///
/// dicom-rs decodes OW into native `u16` in the syntax's own order and OB
/// into `U8` bytes. OW reads with no swap of our own and no copy at all:
/// the returned words borrow the parser-owned value, keeping the approved
/// single-sample-allocation contract. OB 16-bit under a little-endian
/// syntax is byte-identical to OW there, but the parser owns bytes rather
/// than words, so that branch materializes one owned little-endian word
/// vector: a bounded second copy of the raw sample payload, at most
/// `WAVEFORM_MAX_SAMPLES` words, alongside the one calibrated output
/// vector. It runs only after the declared byte length and the channel
/// definition count are validated. Later channel metadata or sample
/// refusals can still follow this allocation. OB 16-bit under a big-endian
/// syntax refuses, because PS3.5 6.2 leaves its word order undefined.
///
/// The length is checked against `2 * channels * samples` before any word
/// is read, truncated and extra refusing by name.
fn sample_words<'a>(
    big_endian: bool,
    group: &'a dicom_object::mem::InMemDicomObject<dicom_object::StandardDataDictionary>,
    samples: u32,
    channels: u32,
) -> Result<Cow<'a, [u16]>, WaveformError> {
    let required = u64::from(channels) * u64::from(samples) * 2;
    let element = group
        .get(TAG_WAVEFORM_DATA)
        .ok_or(WaveformError::SampleForm)?;
    let DicomValue::Primitive(value) = element.value() else {
        return Err(WaveformError::SampleForm);
    };
    let actual = byte_length(value).ok_or(WaveformError::SampleForm)?;
    check_sample_size(required, actual)?;
    match value {
        PrimitiveValue::U16(words) => Ok(Cow::Borrowed(words.as_slice())),
        PrimitiveValue::U8(bytes) => {
            // OB under a big-endian syntax: undefined word order, refused.
            if big_endian {
                return Err(WaveformError::ObBigEndian);
            }
            // Little-endian words, byte-identical to OW there. Read two bytes
            // at a time from the slice, with the total already checked even.
            let mut words = Vec::with_capacity(bytes.len() / 2);
            for pair in bytes.chunks_exact(2) {
                let &[a, b] = pair else {
                    // chunks_exact(2) yields exactly two-byte slices.
                    continue;
                };
                words.push(u16::from_le_bytes([a, b]));
            }
            Ok(Cow::Owned(words))
        }
        _ => Err(WaveformError::SampleForm),
    }
}

fn check_sample_size(required: u64, actual: u64) -> Result<(), WaveformError> {
    if actual < required {
        return Err(WaveformError::Truncated { required, actual });
    }
    if actual > required {
        return Err(WaveformError::Extra { required, actual });
    }
    Ok(())
}

/// The transfer syntax's dispatch path, from the File Meta Information.
fn transfer_path(object: &DefaultDicomObject) -> Option<DispatchPath> {
    let uid = object.meta().transfer_syntax();
    Some(match uid {
        "1.2.840.10008.1.2" => DispatchPath::ImplicitVrLittleEndian,
        "1.2.840.10008.1.2.1" => DispatchPath::ExplicitVrLittleEndian,
        "1.2.840.10008.1.2.2" => DispatchPath::ExplicitVrBigEndian,
        "1.2.840.10008.1.2.1.99" => DispatchPath::DeflatedExplicitVrLittleEndian,
        _ => DispatchPath::Encapsulated,
    })
}

/// The element's byte length, when the value is a byte-shaped primitive.
fn byte_length(value: &PrimitiveValue) -> Option<u64> {
    let length = match value {
        PrimitiveValue::U8(bytes) => bytes.len(),
        PrimitiveValue::U16(words) => words.len().checked_mul(2)?,
        PrimitiveValue::I16(words) => words.len().checked_mul(2)?,
        _ => return None,
    };
    u64::try_from(length).ok()
}

/// The Waveform Padding Value as one raw sample word, when the element is
/// present. The element is encoded like the Waveform Data with one sample
/// only, C.10.9.1.6, so anything else is the absent element as far as this
/// comparison is concerned.
fn read_padding_word(
    group: &dicom_object::mem::InMemDicomObject<dicom_object::StandardDataDictionary>,
) -> Option<Option<u16>> {
    let element = group.get(TAG_PADDING_VALUE)?;
    let DicomValue::Primitive(value) = element.value() else {
        return Some(None);
    };
    let word = match value {
        PrimitiveValue::U16(words) => words.first().copied()?,
        PrimitiveValue::U8(bytes) => {
            let [a, b] = bytes.first_chunk::<2>()?;
            u16::from_le_bytes([*a, *b])
        }
        _ => return Some(None),
    };
    Some(Some(word))
}

/// One channel's fixed arithmetic context, read once per record.
#[derive(Clone, Copy)]
struct ChannelPlan {
    /// The declared channel count, the deinterleave stride.
    channels: u32,
    /// Sampling Frequency, hertz.
    frequency: f64,
    /// One divided by the frequency, seconds per sample.
    interval: f64,
    /// The declared samples per channel.
    samples: u32,
    total: u64,
}

/// One channel: metadata, skew, calibration, and its slice of the record.
///
/// `out` is exactly this channel's chunk of the record, cut by the checked
/// sample count. The channel's own words are strided out of the interleaved
/// stream by the channel count, C.10.9.1.7, so no per-channel copy of the
/// samples exists.
fn read_channel(
    definition: &dicom_object::mem::InMemDicomObject<dicom_object::StandardDataDictionary>,
    index: usize,
    plan: ChannelPlan,
    padding_value: Option<u16>,
    words: &[u16],
    out: &mut [f32],
) -> Result<WaveformChannel, WaveformError> {
    // Waveform Bits Stored, per channel, C.10.9.1.4.4.
    let bits_stored = read_u16(definition, TAG_BITS_STORED).ok_or(WaveformError::BitsStored)?;
    if bits_stored == 0 || bits_stored > 16 {
        return Err(WaveformError::BitsStored);
    }

    // The skews, C.10.9.1.4.3. Both forms present is a conflict, decided
    // from actual element presence: a present but unreadable skew must not
    // masquerade as an absent one and evade the conflict. Both absent is
    // the approved zero skew. A present skew or Channel Offset must then
    // read as a finite scalar under the waveform-skew policy; genuinely
    // absent elements keep their zero defaults.
    let time_skew_present = definition.get(TAG_TIME_SKEW).is_some();
    let sample_skew_present = definition.get(TAG_SAMPLE_SKEW).is_some();
    if time_skew_present && sample_skew_present {
        return Err(WaveformError::SkewConflict);
    }
    let skew_seconds = if time_skew_present {
        present_skew_decimal(definition, TAG_TIME_SKEW)?
    } else if sample_skew_present {
        let count = present_skew_decimal(definition, TAG_SAMPLE_SKEW)?;
        let seconds = count / plan.frequency;
        if !seconds.is_finite() {
            return Err(WaveformError::Skew);
        }
        seconds
    } else {
        0.0
    };
    let channel_offset = if definition.get(TAG_CHANNEL_OFFSET).is_some() {
        present_skew_decimal(definition, TAG_CHANNEL_OFFSET)?
    } else {
        0.0
    };
    let time_offset = skew_seconds + channel_offset;
    if !time_offset.is_finite() {
        return Err(WaveformError::Skew);
    }
    let last_sample_time = time_offset + plan.interval * f64::from(plan.samples - 1);
    if !last_sample_time.is_finite() {
        return Err(WaveformError::Skew);
    }

    // Calibration. A status carrying UNCALIBRATED is carried raw even when
    // a calibration is present, per the approved Channel Status ruling.
    // Otherwise element presence decides: a channel with no sensitivity
    // element is raw with an empty unit, while a present sensitivity claims
    // a calibration, so an empty, unreadable or multi-valued value refuses
    // instead of falling back to raw. With sensitivity present, all three
    // calibration values and a Code Value must read finite.
    let status = joined_status(definition);
    let uncalibrated = status
        .as_ref()
        .is_some_and(|status| status.contains("UNCALIBRATED"));
    let sensitivity_present = definition.get(TAG_CHANNEL_SENSITIVITY).is_some();
    let (unit, calibration) = if !sensitivity_present || uncalibrated {
        (String::new(), None)
    } else {
        let sensitivity_text =
            one_text(definition, TAG_CHANNEL_SENSITIVITY).ok_or(WaveformError::Calibration)?;
        let sensitivity = parse_decimal(sensitivity_text.as_str())
            .filter(|value| value.is_finite())
            .ok_or(WaveformError::Calibration)?;
        let correction = required_decimal(definition, TAG_SENSITIVITY_CORRECTION)?;
        let baseline = required_decimal(definition, TAG_CHANNEL_BASELINE)?;
        let code_value = units_code_value(definition).ok_or(WaveformError::Calibration)?;
        (code_value, Some((sensitivity, correction, baseline)))
    };

    // Decode, pad first, then sign bits, then calibrate. The channel's words
    // are strided by the channel count, channel fastest, C.10.9.1.7. Skip
    // then step walks exactly this channel's words, and the zip with `out`
    // is exact because both sides carry exactly the checked sample count.
    let stride = usize::try_from(plan.channels).unwrap_or(1);
    let channel_words = words.iter().skip(index).step_by(stride);
    for (slot, raw) in out.iter_mut().zip(channel_words) {
        *slot = decode_sample(*raw, bits_stored, padding_value, calibration)?;
    }

    let label = channel_label(definition, index);
    Ok(WaveformChannel {
        label,
        unit,
        time_offset_seconds: time_offset,
        status,
    })
}

/// Narrow one calibrated `f64` to `f32`, the reader's one narrowing.
///
/// The caller has refused a non-finite `f64` result and one outside the
/// finite `f32` range before this cast, so this is the IEEE
/// round-ties-to-even narrowing inside the representable range, the same
/// narrowing `frame_presentation.rs` applies through its own helper. The
/// range check must precede the cast: a finite `f64` above exact
/// `f32::MAX` can round to finite `f32::MAX` instead of infinity,
/// so a finite cast result alone would admit values the approved plan
/// refuses.
#[allow(clippy::cast_possible_truncation)]
fn narrow(value: f64) -> f32 {
    value as f32
}

/// Decode one sample: the padding comparison first, then the sign-bit rule,
/// then the calibration, C.10.9.1.6 and C.10.9.1.7.
fn decode_sample(
    raw: u16,
    bits_stored: u16,
    padding_value: Option<u16>,
    calibration: Option<(f64, f64, f64)>,
) -> Result<f32, WaveformError> {
    // A raw word equal to the Waveform Padding Value is NaN, compared as a
    // raw word before the sign rule and before calibration. The padding word
    // is exempt from the sign extension check even when it is not a
    // sign-extended form of its own Bits Stored.
    if padding_value == Some(raw) {
        return Ok(f32::NAN);
    }

    // Sign extension, C.10.9.1.7: the bits above Bits Stored - 1 shall be
    // the sign extension of bit Bits Stored - 1. The rule differs from pixel
    // data, which does not require it. The value is the masked Bits Stored
    // low bits, sign-extended from bit Bits Stored - 1, never a shift of the
    // whole element. The wide arithmetic keeps every shift in range for
    // Bits Stored 16.
    let bits = u32::from(bits_stored);
    let shift = 16 - bits;
    let wide = u32::from(raw);
    let low = wide & ((1_u32 << bits) - 1);
    let sign = low & (1_u32 << (bits - 1)) != 0;
    if shift > 0 {
        let upper = wide >> bits;
        let extension = if sign { (1_u32 << shift) - 1 } else { 0 };
        if upper != extension {
            return Err(WaveformError::SignBits);
        }
    }
    let stored = if sign {
        i32::try_from(low).unwrap_or(0) - (1_i32 << bits)
    } else {
        i32::try_from(low).unwrap_or(0)
    };

    // Calibration applied exactly once, in f64, narrowed once to f32. The
    // f64 result must be finite AND within the finite f32 range BEFORE the
    // cast: a DS just above exact f32::MAX rounds to finite f32::MAX in the
    // cast, so a finite cast result alone proves nothing and such a
    // calibration refuses. Underflow to a finite zero follows f32 rounding
    // and is not a refusal.
    let value = match calibration {
        Some((sensitivity, correction, baseline)) => {
            f64::from(stored) * sensitivity * correction + baseline
        }
        None => f64::from(stored),
    };
    if !value.is_finite() || value.abs() > f64::from(f32::MAX) {
        return Err(WaveformError::Calibration);
    }
    Ok(narrow(value))
}

/// The channel's label, in the approved order: Channel Label, then the
/// Channel Source Sequence item's Code Meaning, then `Channel N`.
fn channel_label(
    definition: &dicom_object::mem::InMemDicomObject<dicom_object::StandardDataDictionary>,
    index: usize,
) -> String {
    if let Some(label) = one_text(definition, TAG_CHANNEL_LABEL) {
        let trimmed = label.trim_matches(' ').to_owned();
        if !trimmed.is_empty() {
            return trimmed;
        }
    }
    if let Some(source) = definition.get(TAG_CHANNEL_SOURCE)
        && let DicomValue::Sequence(items) = source.value()
        && let Some(item) = items.items().first()
        && let Some(meaning) = one_text(item, Tag(0x0008, 0x0104))
    {
        let trimmed = meaning.trim_matches(' ').to_owned();
        if !trimmed.is_empty() {
            return trimmed;
        }
    }
    format!("Channel {}", index + 1)
}

/// The channel's status components, trimmed and joined with a backslash,
/// when the element is present. Channel Status is CS VM 1-n, so a real
/// value can carry several components such as `INVALID\UNCALIBRATED`, and
/// every component present is preserved in file order.
fn joined_status(
    definition: &dicom_object::mem::InMemDicomObject<dicom_object::StandardDataDictionary>,
) -> Option<String> {
    let element = definition.get(TAG_CHANNEL_STATUS)?;
    let DicomValue::Primitive(value) = element.value() else {
        return None;
    };
    let components = match value {
        PrimitiveValue::Str(text) => vec![text.as_str()],
        PrimitiveValue::Strs(values) => values.iter().map(String::as_str).collect(),
        _ => return None,
    };
    Some(
        components
            .iter()
            .flat_map(|component| {
                component
                    .strip_suffix('\0')
                    .unwrap_or(component)
                    .split('\\')
            })
            .map(|value| value.trim_matches(' '))
            .filter(|value| !value.is_empty())
            .collect::<Vec<_>>()
            .join("\\"),
    )
}

/// The UCUM code value of the Channel Sensitivity Units Sequence item.
fn units_code_value(
    definition: &dicom_object::mem::InMemDicomObject<dicom_object::StandardDataDictionary>,
) -> Option<String> {
    let element = definition.get(TAG_SENSITIVITY_UNITS)?;
    let DicomValue::Sequence(items) = element.value() else {
        return None;
    };
    let item = items.items().first()?;
    one_text(item, TAG_CODE_VALUE).map(|value| value.trim_matches(' ').to_owned())
}

/// One required Decimal String attribute, finite.
fn required_decimal(
    definition: &dicom_object::mem::InMemDicomObject<dicom_object::StandardDataDictionary>,
    tag: Tag,
) -> Result<f64, WaveformError> {
    let text = one_text(definition, tag).ok_or(WaveformError::Calibration)?;
    parse_decimal(text.as_str())
        .filter(|value| value.is_finite())
        .ok_or(WaveformError::Calibration)
}

/// One present Decimal String, required to read as a finite `f64` under the
/// waveform-skew policy. The caller decides presence from the element
/// itself, so an empty, unreadable or multi-valued present value refuses
/// here instead of erasing into an absent default.
fn present_skew_decimal(
    definition: &dicom_object::mem::InMemDicomObject<dicom_object::StandardDataDictionary>,
    tag: Tag,
) -> Result<f64, WaveformError> {
    let text = one_text(definition, tag).ok_or(WaveformError::Skew)?;
    parse_decimal(text.as_str())
        .filter(|value| value.is_finite())
        .ok_or(WaveformError::Skew)
}

/// One Decimal String, the PS3.5 6.2 grammar, finite. The same reading the
/// crate's geometry module makes, reused through its public function.
fn parse_decimal(raw: &str) -> Option<f64> {
    crate::parse_decimal_string(raw)
}

/// One text value, exactly one, from a primitive.
fn one_text(
    object: &dicom_object::mem::InMemDicomObject<dicom_object::StandardDataDictionary>,
    tag: Tag,
) -> Option<String> {
    let element = object.get(tag)?;
    one_str(element.value()).map(str::to_owned)
}

/// One string from a primitive value, exactly one, trimmed of the NULL pad.
fn one_str(
    value: &DicomValue<
        dicom_object::mem::InMemDicomObject<dicom_object::StandardDataDictionary>,
        dicom_core::value::InMemFragment,
    >,
) -> Option<&str> {
    let DicomValue::Primitive(value) = value else {
        return None;
    };
    let text = match value {
        PrimitiveValue::Str(text) => text.as_str(),
        PrimitiveValue::Strs(values) => match values.as_slice() {
            [text] => text.as_str(),
            _ => return None,
        },
        _ => return None,
    };
    Some(text.strip_suffix('\0').unwrap_or(text))
}

/// One US value, exactly one.
fn read_u16(
    object: &dicom_object::mem::InMemDicomObject<dicom_object::StandardDataDictionary>,
    tag: Tag,
) -> Option<u16> {
    let element = object.get(tag)?;
    let DicomValue::Primitive(PrimitiveValue::U16(words)) = element.value() else {
        return None;
    };
    match words.as_slice() {
        [word] => Some(*word),
        _ => None,
    }
}

/// One FL value, exactly one.
fn one_f32(
    value: &DicomValue<
        dicom_object::mem::InMemDicomObject<dicom_object::StandardDataDictionary>,
        dicom_core::value::InMemFragment,
    >,
) -> Option<f32> {
    let DicomValue::Primitive(PrimitiveValue::F32(values)) = value else {
        return None;
    };
    match values.as_slice() {
        [value] => Some(*value),
        _ => None,
    }
}

/// One UL value, exactly one.
fn read_u32(
    object: &dicom_object::mem::InMemDicomObject<dicom_object::StandardDataDictionary>,
    tag: Tag,
) -> Option<u32> {
    let element = object.get(tag)?;
    let DicomValue::Primitive(PrimitiveValue::U32(words)) = element.value() else {
        return None;
    };
    match words.as_slice() {
        [word] => Some(*word),
        _ => None,
    }
}
