//! Private observation bridge from the retained WADO parse to the WFM1 owner.

use dicom_core::value::DataSetSequence;
use dicom_core::{DataElement, DicomValue, Length, PrimitiveValue, Tag, VR};
use dicom_object::{DefaultDicomObject, InMemDicomObject};

use super::{
    Waveform, WaveformError, check_sample_size, check_waveform_class, read_projected_waveform,
    waveform_definitions, waveform_sizing,
};

const BLOCK: usize = 64 * 1024;
const MAX_VALUE: usize = 4 * 64 * 1024 * 1024;

const EMPTY: u32 = 0;
const SEQUENCE: u32 = 1;
const ITEM: u32 = 2;
const END_ITEM: u32 = 3;
const END_SEQUENCE: u32 = 4;
const BYTES: u32 = 5;
const WORDS: u32 = 6;
const SIGNED: u32 = 7;
const LONG: u32 = 8;
const FLOAT: u32 = 9;
const TEXT: u32 = 10;
const STRINGS: u32 = 11;
const END_STRINGS: u32 = 12;
const DATA: u32 = 13;
const SYNTAX: u32 = 14;

const ROOT: &[Tag] = &[
    super::TAG_SOP_CLASS,
    super::TAG_DISPLAY_SCALE,
    super::TAG_WAVEFORM_SEQUENCE,
];
const GROUP: &[Tag] = &[
    super::TAG_NUMBER_OF_CHANNELS,
    super::TAG_NUMBER_OF_SAMPLES,
    super::TAG_SAMPLING_FREQUENCY,
    super::TAG_MULTIPLEX_GROUP_LABEL,
    super::TAG_BITS_ALLOCATED,
    super::TAG_SAMPLE_INTERPRETATION,
    super::TAG_CHANNEL_DEFINITION,
    super::TAG_PADDING_VALUE,
    super::TAG_WAVEFORM_DATA,
];
const CHANNEL: &[Tag] = &[
    super::TAG_CHANNEL_LABEL,
    super::TAG_CHANNEL_STATUS,
    super::TAG_CHANNEL_SOURCE,
    super::TAG_CHANNEL_SENSITIVITY,
    super::TAG_SENSITIVITY_UNITS,
    super::TAG_SENSITIVITY_CORRECTION,
    super::TAG_CHANNEL_BASELINE,
    super::TAG_TIME_SKEW,
    super::TAG_SAMPLE_SKEW,
    super::TAG_CHANNEL_OFFSET,
    super::TAG_BITS_STORED,
];
const CODE: &[Tag] = &[super::TAG_CODE_VALUE, Tag(0x0008, 0x0104)];
const LEVELS: [&[Tag]; 4] = [ROOT, GROUP, CHANNEL, CODE];

/// Emit only values read by the waveform provider, from the already selected object.
/// A false receiver response stops the handoff immediately.
#[doc(hidden)]
pub fn project_waveform(
    source: &DefaultDicomObject,
    mut receive: impl FnMut(u32, u32, &[u8]) -> bool,
) -> bool {
    let big_endian = source.meta().transfer_syntax() == "1.2.840.10008.1.2.2";
    receive(SYNTAX, u32::from(big_endian), &[]) && emit_object(source, 0, &mut receive)
}

fn emit_object(
    source: &InMemDicomObject,
    depth: usize,
    receive: &mut impl FnMut(u32, u32, &[u8]) -> bool,
) -> bool {
    let Some(&tags) = LEVELS.get(depth) else {
        return false;
    };
    for &tag in tags {
        let Some(element) = source.get(tag) else {
            continue;
        };
        let key = u32::from(tag.0) << 16 | u32::from(tag.1);
        let passed = match element.value() {
            DicomValue::Sequence(items) if depth + 1 < LEVELS.len() => {
                // Group and channel counts affect admission. The provider
                // reads only the first item of the optional code sequences.
                let items = items.items();
                let count = if depth == 2 {
                    items.len().min(1)
                } else {
                    items.len()
                };
                let count_bytes = u32::try_from(count).unwrap_or(u32::MAX).to_le_bytes();
                receive(SEQUENCE, key, &count_bytes)
                    && items
                        .iter()
                        .take(count)
                        .all(|item| emit_item(item, depth + 1, receive))
                    && receive(END_SEQUENCE, 0, &[])
            }
            DicomValue::Primitive(value) => emit_value(value, key, receive),
            _ => receive(EMPTY, key, &[]),
        };
        if !passed {
            return false;
        }
    }
    true
}

fn emit_item(
    item: &InMemDicomObject,
    depth: usize,
    receive: &mut impl FnMut(u32, u32, &[u8]) -> bool,
) -> bool {
    receive(ITEM, 0, &[]) && emit_object(item, depth, receive) && receive(END_ITEM, 0, &[])
}

fn emit_value(
    value: &PrimitiveValue,
    tag: u32,
    receive: &mut impl FnMut(u32, u32, &[u8]) -> bool,
) -> bool {
    let kind = match value {
        PrimitiveValue::U8(_) => BYTES,
        PrimitiveValue::U16(_) => WORDS,
        PrimitiveValue::I16(_) => SIGNED,
        PrimitiveValue::U32(_) => LONG,
        PrimitiveValue::F32(_) => FLOAT,
        PrimitiveValue::Str(text) => return emit_scalar(TEXT, tag, text.as_bytes(), receive),
        PrimitiveValue::Strs(parts) => {
            return receive(STRINGS, tag, &[])
                && parts
                    .iter()
                    .all(|part| emit_scalar(TEXT, 0, part.as_bytes(), receive))
                && receive(END_STRINGS, 0, &[]);
        }
        _ => return receive(EMPTY, tag, &[]),
    };
    // dicom-core already exposes a borrowed native-byte view for precisely
    // these typed arrays. Both parts of the conduit use WASM little-endian.
    let bytes = value.to_bytes();
    emit_scalar(kind, tag, &bytes, receive)
}

fn emit_scalar(
    kind: u32,
    tag: u32,
    bytes: &[u8],
    receive: &mut impl FnMut(u32, u32, &[u8]) -> bool,
) -> bool {
    u32::try_from(bytes.len()).is_ok_and(|length| {
        receive(kind, tag, &length.to_le_bytes())
            && bytes.chunks(BLOCK).all(|part| receive(DATA, 0, part))
    })
}

struct Sequence {
    tag: Tag,
    objects: Vec<InMemDicomObject>,
}

struct Scalar {
    kind: u32,
    tag: Tag,
    length: usize,
    written: usize,
    bytes: Vec<u8>,
    sample_words: Option<Vec<u16>>,
}

/// Rebuilds the subset read by the waveform provider from typed fragments.
/// It does not run a parser and owns no multipart or Part 10 byte buffer.
#[doc(hidden)]
pub struct ProjectedWaveform {
    objects: Vec<InMemDicomObject>,
    sequences: Vec<Sequence>,
    strings: Option<(Tag, Vec<String>)>,
    scalar: Option<Scalar>,
    big_endian: Option<bool>,
}

impl Default for ProjectedWaveform {
    fn default() -> Self {
        Self {
            objects: vec![InMemDicomObject::new_empty()],
            sequences: Vec::new(),
            strings: None,
            scalar: None,
            big_endian: None,
        }
    }
}

impl ProjectedWaveform {
    /// Read one projection fragment.
    /// # Errors
    /// Returns a waveform refusal code on invalid shape or a workspace refusal.
    pub fn receive(&mut self, kind: u32, key: u32, bytes: &[u8]) -> Result<(), &'static str> {
        let invalid = "waveform-record";
        let [a, b, c, d] = key.to_be_bytes();
        let tag = Tag(u16::from_be_bytes([a, b]), u16::from_be_bytes([c, d]));
        if self.scalar.is_some() != (kind == DATA) || bytes.len() > BLOCK {
            return Err(invalid);
        }
        match kind {
            SYNTAX => {
                if key > 1 || self.big_endian.is_some() {
                    return Err(invalid);
                }
                self.big_endian = Some(key == 1);
            }
            EMPTY => self.put(tag, PrimitiveValue::Empty.into())?,
            SEQUENCE => {
                if self.sequences.len() + 1 >= LEVELS.len() {
                    return Err(invalid);
                }
                let count = u32::from_le_bytes(bytes.try_into().map_err(|_| invalid)?);
                if tag == super::TAG_WAVEFORM_SEQUENCE {
                    let root = self.objects.last().ok_or(invalid)?;
                    check_waveform_class(root).map_err(|error| error.code())?;
                    if count != 1 {
                        return Err(WaveformError::Groups(count as usize).code());
                    }
                }
                if tag == super::TAG_CHANNEL_DEFINITION {
                    let group = self.objects.last().ok_or(invalid)?;
                    let sizing = waveform_sizing(group).map_err(|error| error.code())?;
                    if sizing.channels != count {
                        return Err(WaveformError::Channels {
                            declared: u16::try_from(sizing.channels).map_err(|_| invalid)?,
                            actual: count as usize,
                        }
                        .code());
                    }
                }
                self.sequences.push(Sequence {
                    tag,
                    objects: Vec::new(),
                });
            }
            ITEM => self.objects.push(InMemDicomObject::new_empty()),
            END_ITEM => {
                if self.objects.len() <= 1 {
                    return Err(invalid);
                }
                let child = self.objects.pop().ok_or(invalid)?;
                self.sequences
                    .last_mut()
                    .ok_or(invalid)?
                    .objects
                    .push(child);
            }
            END_SEQUENCE => {
                let sequence = self.sequences.pop().ok_or(invalid)?;
                self.put(
                    sequence.tag,
                    DataSetSequence::new(sequence.objects, Length::UNDEFINED).into(),
                )?;
            }
            STRINGS => self.strings = Some((tag, Vec::new())),
            END_STRINGS => {
                let (tag, text) = self.strings.take().ok_or(invalid)?;
                self.put(tag, PrimitiveValue::Strs(text.into()).into())?;
            }
            BYTES..=TEXT => {
                let length = u32::from_le_bytes(bytes.try_into().map_err(|_| invalid)?) as usize;
                let mut owned = Vec::new();
                let mut sample_words = None;
                if tag == super::TAG_WAVEFORM_DATA {
                    let group = self.objects.last().ok_or(invalid)?;
                    let sizing = waveform_sizing(group).map_err(|error| error.code())?;
                    waveform_definitions(group, sizing.channels).map_err(|error| error.code())?;
                    if !matches!(kind, BYTES | WORDS | SIGNED) {
                        return Err(WaveformError::SampleForm.code());
                    }
                    check_sample_size(sizing.total * 2, length as u64)
                        .map_err(|error| error.code())?;
                    if kind == SIGNED {
                        return Err(WaveformError::SampleForm.code());
                    }
                    if kind == BYTES && self.big_endian == Some(true) {
                        return Err(WaveformError::ObBigEndian.code());
                    }
                    if kind == WORDS {
                        let mut words = Vec::new();
                        words
                            .try_reserve_exact(length / 2)
                            .map_err(|_| "waveform-too-large")?;
                        sample_words = Some(words);
                    }
                }
                if sample_words.is_none()
                    && (length > MAX_VALUE || owned.try_reserve_exact(length).is_err())
                {
                    return Err("waveform-too-large");
                }
                let scalar = Scalar {
                    kind,
                    tag,
                    length,
                    written: 0,
                    bytes: owned,
                    sample_words,
                };
                if length == 0 {
                    self.finish_scalar(scalar)?;
                } else {
                    self.scalar = Some(scalar);
                }
            }
            DATA => {
                let mut scalar = self.scalar.take().ok_or(invalid)?;
                if bytes.len() > scalar.length - scalar.written {
                    return Err(invalid);
                }
                if let Some(words) = &mut scalar.sample_words {
                    let (chunks, leftover) = bytes.as_chunks::<2>();
                    if !leftover.is_empty() {
                        return Err(invalid);
                    }
                    words.extend(chunks.iter().copied().map(u16::from_le_bytes));
                } else {
                    scalar.bytes.extend(bytes);
                }
                scalar.written += bytes.len();
                if scalar.written == scalar.length {
                    self.finish_scalar(scalar)?;
                } else {
                    self.scalar = Some(scalar);
                }
            }
            _ => return Err(invalid),
        }
        Ok(())
    }

    fn finish_scalar(&mut self, source: Scalar) -> Result<(), &'static str> {
        let invalid = "waveform-record";
        let primitive = match source.kind {
            BYTES => PrimitiveValue::U8(source.bytes.into()),
            WORDS => PrimitiveValue::U16(
                match source.sample_words {
                    Some(words) => words,
                    None => numbers(&source.bytes, u16::from_le_bytes).ok_or(invalid)?,
                }
                .into(),
            ),
            SIGNED => PrimitiveValue::I16(
                numbers(&source.bytes, i16::from_le_bytes)
                    .ok_or(invalid)?
                    .into(),
            ),
            LONG => PrimitiveValue::U32(
                numbers(&source.bytes, u32::from_le_bytes)
                    .ok_or(invalid)?
                    .into(),
            ),
            FLOAT => PrimitiveValue::F32(
                numbers(&source.bytes, f32::from_le_bytes)
                    .ok_or(invalid)?
                    .into(),
            ),
            TEXT => {
                let text = String::from_utf8(source.bytes).map_err(|_| invalid)?;
                if let Some((_, parts)) = &mut self.strings {
                    parts.push(text);
                    return Ok(());
                }
                PrimitiveValue::Str(text)
            }
            _ => return Err(invalid),
        };
        self.put(source.tag, primitive.into())
    }

    fn put(&mut self, tag: Tag, value: DicomValue<InMemDicomObject>) -> Result<(), &'static str> {
        let vr = if matches!(&value, DicomValue::Sequence(_)) {
            VR::SQ
        } else {
            VR::UN
        };
        self.objects
            .last_mut()
            .ok_or("waveform-record")?
            .put(DataElement::new(tag, vr, value));
        Ok(())
    }

    /// Consume the projected source through the unchanged waveform core.
    /// # Errors
    /// Preserves the waveform provider's named refusals.
    pub fn read(mut self, big_endian: bool) -> Result<Waveform, &'static str> {
        if self.objects.len() != 1
            || !self.sequences.is_empty()
            || self.strings.is_some()
            || self.scalar.is_some()
        {
            return Err("waveform-record");
        }
        let object = self.objects.pop().ok_or("waveform-record")?;
        if self.big_endian != Some(big_endian) {
            return Err("waveform-record");
        }
        read_projected_waveform(&object, big_endian).map_err(|error: WaveformError| error.code())
    }
}

fn numbers<T, const N: usize>(bytes: &[u8], unpack: impl Fn([u8; N]) -> T) -> Option<Vec<T>> {
    let (values, leftover) = bytes.as_chunks::<N>();
    leftover
        .is_empty()
        .then(|| values.iter().copied().map(unpack).collect())
}
