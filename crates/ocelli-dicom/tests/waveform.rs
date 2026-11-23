//! F-265 first fixture slice: the AC2 to AC5 positive fixtures for the
//! native waveform reader.
//!
//! Every expected value below is hand-derived from the standard before the
//! reader exists and matches the independent rational and IEEE-754 arithmetic
//! in /tmp/F265-independent-fixture-preparation/expected.json, which was
//! generated before implementation.
//!
//! - AC2, PS3.3 C.10.9.1.7. The sample stream is channel-fastest:
//!   C1S1, C2S1, C3S1, C1S2, C2S2, C3S2. The little-endian words
//!   `01 00 02 00 03 00 FF FF FE FF FD FF` are 0x0001, 0x0002, 0x0003,
//!   0xFFFF, 0xFFFE, 0xFFFD, so the channel-major record is
//!   [1, -1, 2, -2, 3, -3] as f32.
//! - AC3, PS3.3 C.10.9.1.4.2. `stored * sensitivity * correction + baseline`
//!   applied exactly once: 1000 * 0.001 * 2.0 - 1.5 = 0.5 and
//!   -500 * 0.001 * 2.0 - 1.5 = -2.5, narrowed once to f32. A channel with no
//!   sensitivity stays raw in stored units.
//! - AC4, PS3.3 C.10.9.1.7's sign extension sentence and its note that the
//!   rule differs from pixel data. Bits Stored 12 carries 0xFFFF, 0x07FF and
//!   0xF800 right justified, so bit 11 extended gives -1, 2047 and -2048,
//!   which calibrate to the exact narrowed f32 bit patterns 0xbfc04189,
//!   0x40260419 and 0xc0b3126f from expected.json.
//! - AC5, PS3.5 6.2. OW is a byte-order-sensitive word stream following the
//!   transfer syntax, so a big-endian 1.2.840.10008.1.2.2 instance whose
//!   Waveform Data is `00 01 00 02 00 03 FF FF FF FE FF FD` reads the same
//!   three channel vectors, and an OB 16-bit instance under a little-endian
//!   syntax is byte-identical to OW there and reads the same words. The
//!   reader applies no swap of its own: dicom-rs decodes OW words into
//!   native `u16` in the syntax's order.
//!
//! The refusal fixtures that follow cover the AC6 to AC10 and AC12 to AC14
//! refusal classes and the AC5 big-endian OB refusal, each asserting the
//! named stable code and, where the plan names it, the refusal's counts. No
//! expected value is derived from the reader.

use ocelli_dicom::{Waveform, WaveformError, is_waveform_storage, parse_part10, read_waveform};

const GENERAL_ECG: &str = "1.2.840.10008.5.1.4.1.1.9.1.2";
const EXPLICIT_VR_LE: &str = "1.2.840.10008.1.2.1";
const EXPLICIT_VR_BE: &str = "1.2.840.10008.1.2.2";

fn require<T: std::fmt::Debug>(result: Result<T, impl std::fmt::Debug>) -> T {
    assert!(result.is_ok(), "{result:?}");
    let Ok(value) = result else {
        unreachable!("asserted immediately above")
    };
    value
}

fn bits(value: f32) -> u32 {
    value.to_bits()
}

/// Explicit VR element encoding for one byte order, PS3.5 7.1.1 and 7.1.2.
/// These are independent fixture inputs, written from the encoding rules and
/// not from any Ocelli output.
struct Enc {
    big: bool,
}

impl Enc {
    const fn little() -> Self {
        Self { big: false }
    }

    const fn big() -> Self {
        Self { big: true }
    }

    fn words(&self, value: u16) -> [u8; 2] {
        if self.big {
            value.to_be_bytes()
        } else {
            value.to_le_bytes()
        }
    }

    fn quad(&self, value: u32) -> [u8; 4] {
        if self.big {
            value.to_be_bytes()
        } else {
            value.to_le_bytes()
        }
    }

    fn short(&self, tag: (u16, u16), vr: &[u8; 2], value: &[u8]) -> Result<Vec<u8>, String> {
        if !value.len().is_multiple_of(2) {
            return Err("odd element value".to_owned());
        }
        let length = u16::try_from(value.len()).map_err(|_| "element too long".to_owned())?;
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&self.words(tag.0));
        bytes.extend_from_slice(&self.words(tag.1));
        bytes.extend_from_slice(vr);
        bytes.extend_from_slice(&self.words(length));
        bytes.extend_from_slice(value);
        Ok(bytes)
    }

    fn long(&self, tag: (u16, u16), vr: &[u8; 2], value: &[u8]) -> Result<Vec<u8>, String> {
        if !value.len().is_multiple_of(2) {
            return Err("odd element value".to_owned());
        }
        let length = u32::try_from(value.len()).map_err(|_| "element too long".to_owned())?;
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&self.words(tag.0));
        bytes.extend_from_slice(&self.words(tag.1));
        bytes.extend_from_slice(vr);
        bytes.extend_from_slice(&[0_u8, 0]);
        bytes.extend_from_slice(&self.quad(length));
        bytes.extend_from_slice(value);
        Ok(bytes)
    }

    fn item(&self, content: &[u8]) -> Result<Vec<u8>, String> {
        let length = u32::try_from(content.len()).map_err(|_| "item too long".to_owned())?;
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&self.words(0xFFFE));
        bytes.extend_from_slice(&self.words(0xE000));
        bytes.extend_from_slice(&self.quad(length));
        bytes.extend_from_slice(content);
        Ok(bytes)
    }
}

fn ui(text: &str) -> Vec<u8> {
    let mut value = text.as_bytes().to_vec();
    if !value.len().is_multiple_of(2) {
        value.push(0);
    }
    value
}

fn text_pad(text: &str) -> Vec<u8> {
    let mut value = text.as_bytes().to_vec();
    if !value.len().is_multiple_of(2) {
        value.push(b' ');
    }
    value
}

/// File Meta Information, always Explicit VR Little Endian, PS3.10 7.1.
fn file_meta(syntax: &str) -> Result<Vec<u8>, String> {
    let enc = Enc::little();
    let mut body = Vec::new();
    body.extend(enc.long((0x0002, 0x0001), b"OB", &[0_u8, 1])?);
    body.extend(enc.short((0x0002, 0x0002), b"UI", &ui(GENERAL_ECG))?);
    body.extend(enc.short((0x0002, 0x0003), b"UI", &ui("2.25.1"))?);
    body.extend(enc.short((0x0002, 0x0010), b"UI", &ui(syntax))?);
    body.extend(enc.short((0x0002, 0x0012), b"UI", &ui("2.25.2"))?);
    let length = u32::try_from(body.len()).map_err(|_| "meta too long".to_owned())?;
    let mut meta = enc.short((0x0002, 0x0000), b"UL", &enc.quad(length))?;
    meta.extend(body);
    Ok(meta)
}

fn part10(syntax: &str, data_set: &[u8]) -> Result<Vec<u8>, String> {
    let mut bytes = vec![0_u8; 128];
    bytes.extend_from_slice(b"DICM");
    bytes.extend(file_meta(syntax)?);
    bytes.extend_from_slice(data_set);
    Ok(bytes)
}

/// One Channel Definition Sequence item, PS3.3 C.10.9. The units sequence and
/// the calibration trio are present exactly when `sensitivity` is, per the
/// table's 1C rows. No patient attribute is encoded anywhere in a fixture.
fn channel_item(
    enc: &Enc,
    label: &str,
    bits_stored: u16,
    sensitivity: Option<&str>,
    correction: Option<&str>,
    baseline: Option<&str>,
) -> Result<Vec<u8>, String> {
    channel_item_ext(
        enc,
        label,
        bits_stored,
        sensitivity,
        correction,
        baseline,
        (None, None, None, None),
    )
}

/// The extended channel item, carrying the optional Channel Status, the two
/// skew forms and Channel Offset for the refusal fixtures, as the one
/// `extra` tuple of `(status, time skew, sample skew, offset)`. With every
/// option `None` the bytes are exactly what `channel_item` has always
/// written.
fn channel_item_ext(
    enc: &Enc,
    label: &str,
    bits_stored: u16,
    sensitivity: Option<&str>,
    correction: Option<&str>,
    baseline: Option<&str>,
    extra: (Option<&str>, Option<&str>, Option<&str>, Option<&str>),
) -> Result<Vec<u8>, String> {
    let (status, time_skew, sample_skew, offset) = extra;
    let mut item = Vec::new();
    item.extend(enc.short((0x003A, 0x0203), b"SH", &text_pad(label))?);
    if let Some(status) = status {
        item.extend(enc.short((0x003A, 0x0205), b"CS", &text_pad(status))?);
    }
    if let Some(sensitivity) = sensitivity {
        let units = sensitivity_units_item(enc)?;
        let mut sequence = Vec::new();
        sequence.extend(enc.item(&units)?);
        item.extend(enc.short((0x003A, 0x0210), b"DS", &text_pad(sensitivity))?);
        item.extend(enc.long((0x003A, 0x0211), b"SQ", &sequence)?);
        if let Some(correction) = correction {
            item.extend(enc.short((0x003A, 0x0212), b"DS", &text_pad(correction))?);
        }
        if let Some(baseline) = baseline {
            item.extend(enc.short((0x003A, 0x0213), b"DS", &text_pad(baseline))?);
        }
    }
    if let Some(time_skew) = time_skew {
        item.extend(enc.short((0x003A, 0x0214), b"DS", &text_pad(time_skew))?);
    }
    if let Some(sample_skew) = sample_skew {
        item.extend(enc.short((0x003A, 0x0215), b"DS", &text_pad(sample_skew))?);
    }
    if let Some(offset) = offset {
        item.extend(enc.short((0x003A, 0x0218), b"DS", &text_pad(offset))?);
    }
    item.extend(enc.short((0x003A, 0x021A), b"US", &enc.words(bits_stored))?);
    Ok(item)
}

/// One Channel Sensitivity Units item, DCID 82 Measurement Unit, UCUM.
fn sensitivity_units_item(enc: &Enc) -> Result<Vec<u8>, String> {
    let mut item = Vec::new();
    item.extend(enc.short((0x0008, 0x0100), b"SH", &text_pad("uV"))?);
    item.extend(enc.short((0x0008, 0x0102), b"SH", &text_pad("UCUM"))?);
    item.extend(enc.short((0x0008, 0x0104), b"LO", &text_pad("microvolt"))?);
    Ok(item)
}

/// One multiplex group's scalars and data. The interpretation is SS 16-bit in
/// every positive fixture, per the admitted Scope1 form, and `data` is
/// supplied already in the syntax's byte order, which is the fact under test.
/// `interpretation` and `padding` exist for the refusal fixtures and stay
/// `"SS"` and `None` in every positive fixture, so the emitted bytes are
/// unchanged.
struct Group {
    channels: u32,
    samples: u32,
    frequency: &'static str,
    bits_allocated: u16,
    interpretation: &'static str,
    data_vr: &'static [u8; 2],
    data: Vec<u8>,
    padding: Option<u16>,
    channel_items: Vec<Vec<u8>>,
}

/// One Waveform Sequence item's body, PS3.3 C.10.9.
fn waveform_group_item(enc: &Enc, group: &Group) -> Result<Vec<u8>, String> {
    let mut item = Vec::new();
    let channels =
        u16::try_from(group.channels).map_err(|_| "fixture channel count exceeds US".to_owned())?;
    item.extend(enc.short((0x003A, 0x0005), b"US", &enc.words(channels))?);
    item.extend(enc.short((0x003A, 0x0010), b"UL", &enc.quad(group.samples))?);
    item.extend(enc.short((0x003A, 0x001A), b"DS", &text_pad(group.frequency))?);
    item.extend(enc.short((0x003A, 0x0020), b"SH", &text_pad("ECG"))?);
    let mut channel_sequence = Vec::new();
    for channel in &group.channel_items {
        channel_sequence.extend(enc.item(channel)?);
    }
    item.extend(enc.long((0x003A, 0x0200), b"SQ", &channel_sequence)?);
    item.extend(enc.short((0x5400, 0x1004), b"US", &enc.words(group.bits_allocated))?);
    item.extend(enc.short((0x5400, 0x1006), b"CS", &text_pad(group.interpretation))?);
    if let Some(padding) = group.padding {
        item.extend(enc.long((0x5400, 0x100A), b"OW", &enc.words(padding))?);
    }
    item.extend(enc.long((0x5400, 0x1010), group.data_vr, &group.data)?);
    Ok(item)
}

/// One Waveform Sequence item inside a one-item sequence, PS3.3 C.10.9.
fn waveform_dataset(enc: &Enc, group: &Group) -> Result<Vec<u8>, String> {
    waveform_dataset_for(enc, GENERAL_ECG, &[group])
}

/// A data set whose Waveform Sequence carries exactly the supplied group
/// items, for the group-count refusal fixtures. The SOP Class UID is a
/// parameter so the classifier fixtures can name each storage class.
fn waveform_dataset_for(enc: &Enc, sop_class: &str, groups: &[&Group]) -> Result<Vec<u8>, String> {
    let mut sequence = Vec::new();
    for group in groups {
        sequence.extend(enc.item(&waveform_group_item(enc, group)?)?);
    }
    let mut data_set = Vec::new();
    data_set.extend(enc.short((0x0008, 0x0016), b"UI", &ui(sop_class))?);
    data_set.extend(enc.long((0x5400, 0x0100), b"SQ", &sequence)?);
    Ok(data_set)
}

/// Serialize, parse and read one fixture, through the real per-syntax
/// encoding and the real `parse_part10`, with no reader swap of our own.
/// The positive fixtures keep the reviewed construction path exactly.
fn read(syntax: &str, group: &Group) -> Result<Waveform, WaveformError> {
    let enc = if syntax == EXPLICIT_VR_BE {
        Enc::big()
    } else {
        Enc::little()
    };
    let data_set = require(waveform_dataset(&enc, group));
    let bytes = require(part10(syntax, &data_set));
    let parsed = require(parse_part10(&bytes));
    read_waveform(parsed.object())
}

/// The same, naming the SOP Class the fixture declares.
fn read_as(syntax: &str, sop_class: &str, group: &Group) -> Result<Waveform, WaveformError> {
    let enc = if syntax == EXPLICIT_VR_BE {
        Enc::big()
    } else {
        Enc::little()
    };
    let data_set = require(waveform_dataset_for(&enc, sop_class, &[group]));
    let bytes = require(part10_for(sop_class, syntax, &data_set));
    let parsed = require(parse_part10(&bytes));
    read_waveform(parsed.object())
}

/// File Meta Information naming an arbitrary SOP Class, for the classifier
/// fixtures. The positive path is unchanged: `file_meta` keeps naming
/// GENERAL_ECG and `part10` keeps calling it.
fn part10_for(sop_class: &str, syntax: &str, data_set: &[u8]) -> Result<Vec<u8>, String> {
    let enc = Enc::little();
    let mut body = Vec::new();
    body.extend(enc.long((0x0002, 0x0001), b"OB", &[0_u8, 1])?);
    body.extend(enc.short((0x0002, 0x0002), b"UI", &ui(sop_class))?);
    body.extend(enc.short((0x0002, 0x0003), b"UI", &ui("2.25.1"))?);
    body.extend(enc.short((0x0002, 0x0010), b"UI", &ui(syntax))?);
    body.extend(enc.short((0x0002, 0x0012), b"UI", &ui("2.25.2"))?);
    let length = u32::try_from(body.len()).map_err(|_| "meta too long".to_owned())?;
    let mut meta = enc.short((0x0002, 0x0000), b"UL", &enc.quad(length))?;
    meta.extend(body);
    let mut bytes = vec![0_u8; 128];
    bytes.extend_from_slice(b"DICM");
    bytes.extend(meta);
    bytes.extend_from_slice(data_set);
    Ok(bytes)
}

#[test]
fn ac2_le_words_deinterleave_channel_fastest() {
    // PS3.3 C.10.9.1.7. The stream is C1S1, C2S1, C3S1, C1S2, C2S2, C3S2, so
    // channel 0 is [1, -1], channel 1 is [2, -2] and channel 2 is [3, -3].
    // Raw f32: 1.0 = 0x3f800000, -1.0 = 0xbf800000, 2.0 = 0x40000000,
    // -2.0 = 0xc0000000, 3.0 = 0x40400000, -3.0 = 0xc0400000.
    let group = Group {
        channels: 3,
        samples: 2,
        frequency: "500",
        bits_allocated: 16,
        interpretation: "SS",
        data_vr: b"OW",
        data: vec![
            0x01, 0x00, 0x02, 0x00, 0x03, 0x00, 0xFF, 0xFF, 0xFE, 0xFF, 0xFD, 0xFF,
        ],
        padding: None,
        channel_items: vec![
            require(channel_item(&Enc::little(), "I", 16, None, None, None)),
            require(channel_item(&Enc::little(), "II", 16, None, None, None)),
            require(channel_item(&Enc::little(), "III", 16, None, None, None)),
        ],
    };
    let record = require(read(EXPLICIT_VR_LE, &group));
    assert_eq!(record.header().samples, 2);
    assert_eq!(
        record.header().sampling_frequency.to_bits(),
        500.0_f64.to_bits()
    );
    assert_eq!(record.header().bits_allocated, 16);
    assert_eq!(record.header().channels.len(), 3);
    assert_eq!(record.header().sample_interpretation, "SS");
    assert_eq!(record.header().multiplex_group_label, "ECG");
    assert_eq!(
        record
            .header()
            .channels
            .iter()
            .map(|channel| channel.label.as_str())
            .collect::<Vec<_>>(),
        ["I", "II", "III"]
    );
    assert_eq!(record.samples().len(), 6);
    let expected = [
        0x3f80_0000,
        0xbf80_0000,
        0x4000_0000,
        0xc000_0000,
        0x4040_0000,
        0xc040_0000,
    ];
    for (sample, expected_bits) in record.samples().iter().zip(expected) {
        assert_eq!(bits(*sample), expected_bits);
    }
}

#[test]
fn ac3_calibration_applies_once_and_an_uncalibrated_channel_stays_raw() {
    // PS3.3 C.10.9.1.4.2. Words 1000 and -500 for the calibrated channel 0,
    // words 7 and -9 for the raw channel 1, interleaved little-endian:
    // C1S1=1000 (0x03E8), C2S1=7 (0x0007), C1S2=-500 (0xFE0C),
    // C2S2=-9 (0xFFF7), per C.10.9.1.7. Calibrated:
    // 1000 * 0.001 * 2.0 - 1.5 = 0.5 = 0x3f000000 and
    // -500 * 0.001 * 2.0 - 1.5 = -2.5 = 0xc0200000, the expected.json rows.
    // The raw channel keeps its stored values: 7.0 = 0x40e00000 and
    // -9.0 = 0xc1100000, with no unit.
    let group = Group {
        channels: 2,
        samples: 2,
        frequency: "500",
        bits_allocated: 16,
        interpretation: "SS",
        data_vr: b"OW",
        data: vec![0xE8, 0x03, 0x07, 0x00, 0x0C, 0xFE, 0xF7, 0xFF],
        padding: None,
        channel_items: vec![
            require(channel_item(
                &Enc::little(),
                "II",
                16,
                Some("0.001"),
                Some("2.0"),
                Some("-1.5"),
            )),
            require(channel_item(&Enc::little(), "X", 16, None, None, None)),
        ],
    };
    let record = require(read(EXPLICIT_VR_LE, &group));
    assert_eq!(record.header().channels.len(), 2);
    assert_eq!(record.header().samples, 2);
    assert_eq!(
        record.header().channels.first().map(|c| c.unit.as_str()),
        Some("uV")
    );
    assert_eq!(
        record.header().channels.get(1).map(|c| c.unit.as_str()),
        Some("")
    );
    let expected = [0x3f00_0000, 0xc020_0000, 0x40e0_0000, 0xc110_0000];
    assert_eq!(record.samples().len(), expected.len());
    for (sample, expected_bits) in record.samples().iter().zip(expected) {
        assert_eq!(bits(*sample), expected_bits);
    }
}

#[test]
fn ac4_twelve_bit_words_sign_extend_to_the_exact_narrowed_f32() {
    // PS3.3 C.10.9.1.7. Bits Stored 12, right justified in 16 bits. The
    // conformant words 0xFFFF, 0x07FF and 0xF800 have upper bits that are the
    // sign extension of bit 11, so they read -1, 2047 and -2048. Under AC3's
    // calibration the exact f64 results narrow once to the f32 bit patterns
    // expected.json carries: -1.502 = 0xbfc04189, 2.594 = 0x40260419 and
    // -5.596 = 0xc0b3126f.
    let group = Group {
        channels: 1,
        samples: 3,
        frequency: "500",
        bits_allocated: 16,
        interpretation: "SS",
        data_vr: b"OW",
        data: vec![0xFF, 0xFF, 0xFF, 0x07, 0x00, 0xF8],
        padding: None,
        channel_items: vec![require(channel_item(
            &Enc::little(),
            "II",
            12,
            Some("0.001"),
            Some("2.0"),
            Some("-1.5"),
        ))],
    };
    let record = require(read(EXPLICIT_VR_LE, &group));
    assert_eq!(record.header().samples, 3);
    assert_eq!(record.samples().len(), 3);
    let expected = [0xbfc0_4189, 0x4026_0419, 0xc0b3_126f];
    for (sample, expected_bits) in record.samples().iter().zip(expected) {
        assert_eq!(bits(*sample), expected_bits);
    }
}

#[test]
fn ac5_big_endian_ow_reads_the_same_vectors() {
    // PS3.5 6.2. OW is a stream of 16-bit words following the transfer
    // syntax, so the big-endian stream 00 01 00 02 00 03 FF FF FF FE FF FD is
    // the same words as AC2's little-endian stream, and the same three
    // channel vectors must come out. The reader applies no swap: dicom-rs
    // decodes OW into native u16 in the syntax's order.
    let be_group = Group {
        channels: 3,
        samples: 2,
        frequency: "500",
        bits_allocated: 16,
        interpretation: "SS",
        data_vr: b"OW",
        data: vec![
            0x00, 0x01, 0x00, 0x02, 0x00, 0x03, 0xFF, 0xFF, 0xFF, 0xFE, 0xFF, 0xFD,
        ],
        padding: None,
        channel_items: vec![
            require(channel_item(&Enc::big(), "I", 16, None, None, None)),
            require(channel_item(&Enc::big(), "II", 16, None, None, None)),
            require(channel_item(&Enc::big(), "III", 16, None, None, None)),
        ],
    };
    let record = require(read(EXPLICIT_VR_BE, &be_group));
    let expected = [
        0x3f80_0000,
        0xbf80_0000,
        0x4000_0000,
        0xc000_0000,
        0x4040_0000,
        0xc040_0000,
    ];
    assert_eq!(record.header().samples, 2);
    assert_eq!(record.samples().len(), expected.len());
    for (sample, expected_bits) in record.samples().iter().zip(expected) {
        assert_eq!(bits(*sample), expected_bits);
    }
}

#[test]
fn ac5_little_endian_ob_reads_the_same_vectors() {
    // PS3.5 6.2. OB is an octet-stream insensitive to byte ordering, so
    // 16-bit samples under a little-endian syntax are byte-identical to OW
    // there and read as the same little-endian words.
    let ob_group = Group {
        channels: 3,
        samples: 2,
        frequency: "500",
        bits_allocated: 16,
        interpretation: "SS",
        data_vr: b"OB",
        data: vec![
            0x01, 0x00, 0x02, 0x00, 0x03, 0x00, 0xFF, 0xFF, 0xFE, 0xFF, 0xFD, 0xFF,
        ],
        padding: None,
        channel_items: vec![
            require(channel_item(&Enc::little(), "I", 16, None, None, None)),
            require(channel_item(&Enc::little(), "II", 16, None, None, None)),
            require(channel_item(&Enc::little(), "III", 16, None, None, None)),
        ],
    };
    let record = require(read(EXPLICIT_VR_LE, &ob_group));
    let expected = [
        0x3f80_0000,
        0xbf80_0000,
        0x4000_0000,
        0xc000_0000,
        0x4040_0000,
        0xc040_0000,
    ];
    assert_eq!(record.header().samples, 2);
    assert_eq!(record.samples().len(), expected.len());
    for (sample, expected_bits) in record.samples().iter().zip(expected) {
        assert_eq!(bits(*sample), expected_bits);
    }
}

// ---------------------------------------------------------------------------
// Refusal fixtures, AC5 refusal, AC6 to AC10 and AC12 to AC14
// ---------------------------------------------------------------------------

use ocelli_dicom::WAVEFORM_MAX_SAMPLES;

const RESPIRATORY: &str = "1.2.840.10008.5.1.4.1.1.9.6.1";
const ECG_32BIT: &str = "1.2.840.10008.5.1.4.1.1.9.1.4";
const ULTRASOUND_WAVEFORM: &str = "1.2.840.10008.5.1.4.1.1.601.5";
const CT_IMAGE: &str = "1.2.840.10008.5.1.4.1.1.2";

/// The reviewed sixteen storage classes, transcribed from
/// `packages/core/src/tid2010.ts` lines 176 to 191, the source of record.
const REVIEWED: [&str; 16] = [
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

/// The five classes the display path admits, cornerstone's isEcgInstance set.
const ADMITTED: [&str; 5] = [
    "1.2.840.10008.5.1.4.1.1.9.1.1",
    "1.2.840.10008.5.1.4.1.1.9.1.2",
    "1.2.840.10008.5.1.4.1.1.9.1.3",
    "1.2.840.10008.5.1.4.1.1.9.2.1",
    "1.2.840.10008.5.1.4.1.1.9.3.1",
];

/// The first element of a slice, for assertions that would otherwise index.
fn first<T: Clone>(values: &[T]) -> T {
    let Some(value) = values.first().cloned() else {
        unreachable!("the asserted length is checked before this call")
    };
    value
}

/// The second element of a slice, for assertions that would otherwise index.
fn second<T: Clone>(values: &[T]) -> T {
    let Some(value) = values.get(1).cloned() else {
        unreachable!("the asserted length is checked before this call")
    };
    value
}

/// Assert a refusal and return it, for code and payload assertions.
fn refuse<T: std::fmt::Debug>(result: Result<T, WaveformError>) -> WaveformError {
    assert!(result.is_err(), "expected a named refusal, got {result:?}");
    match result {
        Err(error) => error,
        Ok(_) => unreachable!("asserted immediately above"),
    }
}

/// A minimal raw group with no calibration: SS 16, OW, 500 Hz, bits stored
/// 16, one item per channel, labels only.
fn raw_group(channels: u32, samples: u32, data: Vec<u8>) -> Group {
    let enc = Enc::little();
    let items = (0..channels)
        .map(|index| {
            require(channel_item(
                &enc,
                labels(index as usize).as_str(),
                16,
                None,
                None,
                None,
            ))
        })
        .collect();
    Group {
        channels,
        samples,
        frequency: "500",
        bits_allocated: 16,
        interpretation: "SS",
        data_vr: b"OW",
        data,
        padding: None,
        channel_items: items,
    }
}

fn labels(index: usize) -> String {
    format!("Ch{index}")
}

/// A group item with only the elements supplied, for the missing-element and
/// count refusals. `channel_count` empty Channel Definition items are
/// written.
fn flexible_group_item(
    enc: &Enc,
    counts: (Option<u16>, Option<u32>, Option<&str>),
    bits_allocated: u16,
    interpretation: &str,
    channel_count: usize,
    data: &[u8],
) -> Result<Vec<u8>, String> {
    let (channels, samples, frequency) = counts;
    let mut item = Vec::new();
    if let Some(channels) = channels {
        item.extend(enc.short((0x003A, 0x0005), b"US", &enc.words(channels))?);
    }
    if let Some(samples) = samples {
        item.extend(enc.short((0x003A, 0x0010), b"UL", &enc.quad(samples))?);
    }
    if let Some(frequency) = frequency {
        item.extend(enc.short((0x003A, 0x001A), b"DS", &text_pad(frequency))?);
    }
    let mut channel_sequence = Vec::new();
    for _ in 0..channel_count {
        channel_sequence.extend(enc.item(&[])?);
    }
    item.extend(enc.long((0x003A, 0x0200), b"SQ", &channel_sequence)?);
    item.extend(enc.short((0x5400, 0x1004), b"US", &enc.words(bits_allocated))?);
    item.extend(enc.short((0x5400, 0x1006), b"CS", &text_pad(interpretation))?);
    item.extend(enc.long((0x5400, 0x1010), b"OW", data)?);
    Ok(item)
}

/// Serialize and parse a data set whose Waveform Sequence carries exactly the
/// supplied group item bodies, then read it.
fn read_group_items(
    syntax: &str,
    sop_class: &str,
    items: &[Vec<u8>],
) -> Result<Waveform, WaveformError> {
    let enc = if syntax == EXPLICIT_VR_BE {
        Enc::big()
    } else {
        Enc::little()
    };
    let mut sequence = Vec::new();
    for item in items {
        sequence.extend(require(enc.item(item)));
    }
    let mut data_set = Vec::new();
    data_set.extend(require(enc.short((0x0008, 0x0016), b"UI", &ui(sop_class))));
    data_set.extend(require(enc.long((0x5400, 0x0100), b"SQ", &sequence)));
    let bytes = require(part10_for(sop_class, syntax, &data_set));
    let parsed = require(parse_part10(&bytes));
    read_waveform(parsed.object())
}

#[test]
fn ac5_big_endian_ob_sixteen_bit_refuses_the_undefined_word_order() {
    // PS3.5 6.2. OB is an octet-stream insensitive to byte ordering, so the
    // word order of 16-bit samples in a big-endian data set is undefined by
    // the standard, and the reader refuses rather than guessing.
    let group = Group {
        channels: 3,
        samples: 2,
        frequency: "500",
        bits_allocated: 16,
        interpretation: "SS",
        data_vr: b"OB",
        data: vec![
            0x00, 0x01, 0x00, 0x02, 0x00, 0x03, 0xFF, 0xFF, 0xFF, 0xFE, 0xFF, 0xFD,
        ],
        padding: None,
        channel_items: vec![
            require(channel_item(&Enc::big(), "I", 16, None, None, None)),
            require(channel_item(&Enc::big(), "II", 16, None, None, None)),
            require(channel_item(&Enc::big(), "III", 16, None, None, None)),
        ],
    };
    let error = refuse(read(EXPLICIT_VR_BE, &group));
    assert_eq!(error.code(), "waveform-vr");
}

#[test]
fn ac6_truncated_and_extra_waveform_data_refuse_by_name() {
    // One channel, three samples, six bytes required. Four bytes refuse
    // truncated, eight refuse extra, both before any sample is read.
    let short = raw_group(1, 3, vec![0x01, 0x00, 0xFF, 0xFF]);
    let error = refuse(read(EXPLICIT_VR_LE, &short));
    assert_eq!(error.code(), "waveform-truncated");
    assert_eq!(
        error,
        WaveformError::Truncated {
            required: 6,
            actual: 4,
        }
    );

    let long = raw_group(1, 3, vec![0x01, 0x00, 0xFF, 0xFF, 0x02, 0x00, 0x03, 0x00]);
    let error = refuse(read(EXPLICIT_VR_LE, &long));
    assert_eq!(error.code(), "waveform-extra");
    assert_eq!(
        error,
        WaveformError::Extra {
            required: 6,
            actual: 8,
        }
    );
}

#[test]
fn ac7_zero_and_two_waveform_sequence_items_refuse_by_name() {
    // PS3.3 C.10.9 requires one or more Items, and this reader reads exactly
    // one multiplex group. Zero and two refuse; nothing draws the first.
    let empty = read_group_items(EXPLICIT_VR_LE, GENERAL_ECG, &[]);
    let error = refuse(empty);
    assert_eq!(error.code(), "waveform-groups");
    assert_eq!(error, WaveformError::Groups(0));

    let one = require(flexible_group_item(
        &Enc::little(),
        (Some(1), Some(1), Some("500")),
        16,
        "SS",
        1,
        &[0x01, 0x00],
    ));
    let two = read_group_items(EXPLICIT_VR_LE, GENERAL_ECG, &[one.clone(), one]);
    let error = refuse(two);
    assert_eq!(error.code(), "waveform-groups");
    assert_eq!(error, WaveformError::Groups(2));
}

#[test]
fn ac8_absent_zero_and_unusable_counts_refuse_by_name() {
    // A count element absent refuses waveform-count, PS3.3 C.10.9 Type 1.
    let missing_channels = vec![require(flexible_group_item(
        &Enc::little(),
        (None, Some(1), Some("500")),
        16,
        "SS",
        1,
        &[0x01, 0x00],
    ))];
    let error = refuse(read_group_items(
        EXPLICIT_VR_LE,
        GENERAL_ECG,
        &missing_channels,
    ));
    assert_eq!(error.code(), "waveform-count");

    let missing_samples = vec![require(flexible_group_item(
        &Enc::little(),
        (Some(1), None, Some("500")),
        16,
        "SS",
        1,
        &[0x01, 0x00],
    ))];
    let error = refuse(read_group_items(
        EXPLICIT_VR_LE,
        GENERAL_ECG,
        &missing_samples,
    ));
    assert_eq!(error.code(), "waveform-count");

    // A zero channel count and a zero sample count refuse waveform-count.
    let zero_channels = vec![require(flexible_group_item(
        &Enc::little(),
        (Some(0), Some(1), Some("500")),
        16,
        "SS",
        1,
        &[0x01, 0x00],
    ))];
    let error = refuse(read_group_items(
        EXPLICIT_VR_LE,
        GENERAL_ECG,
        &zero_channels,
    ));
    assert_eq!(error.code(), "waveform-count");
    let zero_samples = vec![require(flexible_group_item(
        &Enc::little(),
        (Some(1), Some(0), Some("500")),
        16,
        "SS",
        1,
        &[],
    ))];
    let error = refuse(read_group_items(EXPLICIT_VR_LE, GENERAL_ECG, &zero_samples));
    assert_eq!(error.code(), "waveform-count");
}

#[test]
fn ac8_a_total_over_the_bound_refuses_too_large_before_any_data_is_examined() {
    // The bound is the design plan's WAVEFORM_MAX_SAMPLES on the total
    // channels times samples. The declared total exceeds it, and the refusal
    // fires before the Waveform Data length is even compared, so the small
    // data element here cannot turn it into a truncation.
    let group = raw_group(
        1,
        u32::try_from(WAVEFORM_MAX_SAMPLES + 1).unwrap_or(1),
        vec![0x01, 0x00],
    );
    let error = refuse(read(EXPLICIT_VR_LE, &group));
    assert_eq!(error.code(), "waveform-too-large");
    assert_eq!(
        error,
        WaveformError::TooLarge {
            total: WAVEFORM_MAX_SAMPLES + 1,
        }
    );

    // A wide group over the bound the other way.
    let group = raw_group(4096, 1025, vec![0x01, 0x00]);
    let error = refuse(read(EXPLICIT_VR_LE, &group));
    assert_eq!(error.code(), "waveform-too-large");
}

#[test]
fn ac8_a_channel_definition_count_mismatch_refuses_by_name() {
    // Two declared channels, one Channel Definition item.
    let mismatched = vec![require(flexible_group_item(
        &Enc::little(),
        (Some(2), Some(1), Some("500")),
        16,
        "SS",
        1,
        &[0x01, 0x00, 0x02, 0x00],
    ))];
    let error = refuse(read_group_items(EXPLICIT_VR_LE, GENERAL_ECG, &mismatched));
    assert_eq!(error.code(), "waveform-channels");
    assert_eq!(
        error,
        WaveformError::Channels {
            declared: 2,
            actual: 1,
        }
    );
}

#[test]
fn ac8_an_unusable_sampling_frequency_refuses_by_name() {
    // Missing, zero, negative, non-finite in f64, and the finite positive
    // 1e-320 whose reciprocal overflows the f64 range all refuse
    // waveform-frequency. None may fall back to a guessed default.
    for frequency in [None, Some("0"), Some("-5"), Some("1e999"), Some("1e-320")] {
        let bad = vec![require(flexible_group_item(
            &Enc::little(),
            (Some(1), Some(1), frequency),
            16,
            "SS",
            1,
            &[0x01, 0x00],
        ))];
        let error = refuse(read_group_items(EXPLICIT_VR_LE, GENERAL_ECG, &bad));
        assert_eq!(error.code(), "waveform-frequency", "{frequency:?}");
    }
}

#[test]
fn ac8_anything_but_ss_sixteen_refuses_the_interpretation() {
    // C.10.9.1.5, Table C.10-10. SB, US and SS with 8 bits allocated are all
    // outside the admitted SS 16 form.
    for interpretation in ["SB", "US"] {
        let bad = vec![require(flexible_group_item(
            &Enc::little(),
            (Some(1), Some(1), Some("500")),
            16,
            interpretation,
            1,
            &[0x01, 0x00],
        ))];
        let error = refuse(read_group_items(EXPLICIT_VR_LE, GENERAL_ECG, &bad));
        assert_eq!(error.code(), "waveform-interpretation", "{interpretation}");
    }
    let eight_bit = vec![require(flexible_group_item(
        &Enc::little(),
        (Some(1), Some(1), Some("500")),
        8,
        "SS",
        1,
        &[0x01, 0x02],
    ))];
    let error = refuse(read_group_items(EXPLICIT_VR_LE, GENERAL_ECG, &eight_bit));
    assert_eq!(error.code(), "waveform-interpretation");
}

#[test]
fn ac8_a_bits_stored_outside_one_to_sixteen_refuses_by_name() {
    // C.10.9.1.4.4. Zero and 17 both refuse waveform-bits-stored.
    for bits_stored in [0_u16, 17] {
        let enc = Enc::little();
        let mut group = raw_group(1, 1, vec![0x01, 0x00]);
        group.channel_items = vec![require(channel_item(
            &enc,
            "Ch0",
            bits_stored,
            None,
            None,
            None,
        ))];
        let error = refuse(read(EXPLICIT_VR_LE, &group));
        assert_eq!(error.code(), "waveform-bits-stored", "{bits_stored}");
    }
}

#[test]
fn ac9_an_incomplete_or_non_finite_calibration_refuses_by_name() {
    // C.10.9 Table C.10-9's 1C rows: sensitivity present requires the units
    // sequence with a Code Value, the correction factor and the baseline.
    // No case quietly defaults. One channel, one sample, stored 1000.
    type CalibrationCase = (
        &'static str,
        Option<&'static str>,
        Option<&'static str>,
        Option<&'static str>,
    );
    let cases: [CalibrationCase; 6] = [
        (
            "no units sequence",
            Some("0.001"),
            Some("2.0"),
            Some("-1.5"),
        ),
        ("no code value", Some("0.001"), Some("2.0"), Some("-1.5")),
        ("no correction", Some("0.001"), None, Some("-1.5")),
        ("no baseline", Some("0.001"), Some("2.0"), None),
        (
            "non-finite sensitivity",
            Some("1e999"),
            Some("2.0"),
            Some("-1.5"),
        ),
        (
            "non-finite baseline",
            Some("0.001"),
            Some("2.0"),
            Some("1e999"),
        ),
    ];
    for (name, sensitivity, correction, baseline) in cases {
        let without_units = name == "no units sequence";
        let without_code = name == "no code value";
        let calibration = sensitivity.map(|text| {
            let units = if without_units { None } else { Some("uV") };
            let code = if without_units || without_code {
                None
            } else {
                Some("uV")
            };
            (text, units, code)
        });
        let error = refuse(read(
            EXPLICIT_VR_LE,
            &calibration_group(1, 1, &[0xE8, 0x03], calibration, correction, baseline),
        ));
        assert_eq!(error.code(), "waveform-calibration", "{name}");
    }
}

#[test]
fn ac9_a_calibration_overflowing_the_f32_range_refuses_and_a_nearby_one_succeeds() {
    // SS 32767 with sensitivity 1e38, correction 1, baseline 0 is
    // 3.2767e42 in f64, beyond the finite f32 range, and refuses
    // waveform-calibration. The same stored value with sensitivity 1e30 is
    // 3.2767e34, inside the range, and succeeds with the independently
    // computed f32 bits 0x78c9f136.
    let overflowing = calibration_group(
        1,
        1,
        &[0xFF, 0x7F],
        Some(("1e38", Some("uV"), Some("uV"))),
        Some("1"),
        Some("0"),
    );
    let error = refuse(read(EXPLICIT_VR_LE, &overflowing));
    assert_eq!(error.code(), "waveform-calibration");

    let nearby = calibration_group(
        1,
        1,
        &[0xFF, 0x7F],
        Some(("1e30", Some("uV"), Some("uV"))),
        Some("1"),
        Some("0"),
    );
    let record = require(read(EXPLICIT_VR_LE, &nearby));
    assert_eq!(record.samples().len(), 1);
    assert_eq!(bits(first(record.samples())), 0x78c9_f136);
}

/// A one-channel group whose calibration trio is assembled piecewise, for
/// the AC9 fixtures. `code` `None` drops the Code Value from the units item,
/// `units` `None` drops the whole units sequence.
fn calibration_group(
    channels: u32,
    samples: u32,
    data: &[u8],
    sensitivity: Option<(&str, Option<&str>, Option<&str>)>,
    correction: Option<&str>,
    baseline: Option<&str>,
) -> Group {
    let (sensitivity, units, code) = match sensitivity {
        Some((text, units, code)) => (Some(text), units, code),
        None => (None, None, None),
    };
    let enc = Enc::little();
    let mut item = Vec::new();
    item.extend(require(enc.short(
        (0x003A, 0x0203),
        b"SH",
        &text_pad("Ch0"),
    )));
    if let Some(sensitivity) = sensitivity {
        item.extend(require(enc.short(
            (0x003A, 0x0210),
            b"DS",
            &text_pad(sensitivity),
        )));
        if units.is_some() {
            let mut units_item = Vec::new();
            if let Some(code_value) = code {
                units_item.extend(require(enc.short(
                    (0x0008, 0x0100),
                    b"SH",
                    &text_pad(code_value),
                )));
            }
            units_item.extend(require(enc.short(
                (0x0008, 0x0102),
                b"SH",
                &text_pad("UCUM"),
            )));
            units_item.extend(require(enc.short(
                (0x0008, 0x0104),
                b"LO",
                &text_pad("microvolt"),
            )));
            let mut sequence = Vec::new();
            sequence.extend(require(enc.item(&units_item)));
            item.extend(require(enc.long((0x003A, 0x0211), b"SQ", &sequence)));
        }
        if let Some(correction) = correction {
            item.extend(require(enc.short(
                (0x003A, 0x0212),
                b"DS",
                &text_pad(correction),
            )));
        }
        if let Some(baseline) = baseline {
            item.extend(require(enc.short(
                (0x003A, 0x0213),
                b"DS",
                &text_pad(baseline),
            )));
        }
    }
    item.extend(require(enc.short(
        (0x003A, 0x021A),
        b"US",
        &enc.words(16_u16),
    )));
    Group {
        channels,
        samples,
        frequency: "500",
        bits_allocated: 16,
        interpretation: "SS",
        data_vr: b"OW",
        data: data.to_vec(),
        padding: None,
        channel_items: vec![item],
    }
}

#[test]
fn ac10_both_skews_refuse_and_a_single_skew_shifts_the_time_axis() {
    // C.10.9.1.4.3. Both skew forms present refuses waveform-skew. Sample
    // skew 10 at fs 500 plus Channel Offset 0.005 s puts channel 0's first
    // sample at exactly 0.025 s, the independently computed f64 bit pattern
    // 0x3f9999999999999a. Neither skew element is zero skew.
    let enc = Enc::little();
    let mut conflict = raw_group(1, 1, vec![0x01, 0x00]);
    conflict.channel_items = vec![require(channel_item_ext(
        &enc,
        "Ch0",
        16,
        None,
        None,
        None,
        (None, Some("0.02"), Some("10"), None),
    ))];
    let error = refuse(read(EXPLICIT_VR_LE, &conflict));
    assert_eq!(error.code(), "waveform-skew");

    let mut shifted = raw_group(1, 2, vec![0x01, 0x00, 0x02, 0x00]);
    shifted.channel_items = vec![require(channel_item_ext(
        &enc,
        "Ch0",
        16,
        None,
        None,
        None,
        (None, None, Some("10"), Some("0.005")),
    ))];
    let record = require(read(EXPLICIT_VR_LE, &shifted));
    let offset_bits = first(&record.header().channels)
        .time_offset_seconds
        .to_bits();
    assert_eq!(offset_bits, 0x3f99_9999_9999_999a_u64);

    let plain = raw_group(1, 1, vec![0x01, 0x00]);
    let record = require(read(EXPLICIT_VR_LE, &plain));
    assert_eq!(
        first(&record.header().channels)
            .time_offset_seconds
            .to_bits(),
        0_u64
    );

    // A non-finite channel time sum refuses before publication.
    let mut infinite = raw_group(1, 1, vec![0x01, 0x00]);
    infinite.channel_items = vec![require(channel_item_ext(
        &enc,
        "Ch0",
        16,
        None,
        None,
        None,
        (None, Some("1e308"), None, Some("1e308")),
    ))];
    let error = refuse(read(EXPLICIT_VR_LE, &infinite));
    assert_eq!(error.code(), "waveform-skew");
}

#[test]
fn ac12_the_padding_word_is_nan_and_exempt_from_the_sign_rule() {
    // C.10.9.1.6, and the approved comparison order: a raw word equal to the
    // Waveform Padding Value is NaN, compared before the sign rule and
    // before calibration. Bits Stored 12, padding word 0x7FFF, which is not
    // a sign-extended 12-bit form, so the exemption is observable. The
    // padding sample is NaN, bits 0x7fc00000, and the neighbouring
    // sign-extended 0x07FF calibrates to 2.594 = 0x40260419.
    let enc = Enc::little();
    let group = Group {
        channels: 1,
        samples: 2,
        frequency: "500",
        bits_allocated: 16,
        interpretation: "SS",
        data_vr: b"OW",
        data: vec![0xFF, 0x7F, 0xFF, 0x07],
        padding: Some(0x7FFF),
        channel_items: vec![require(channel_item(
            &enc,
            "Ch0",
            12,
            Some("0.001"),
            Some("2.0"),
            Some("-1.5"),
        ))],
    };
    let record = require(read(EXPLICIT_VR_LE, &group));
    assert_eq!(record.samples().len(), 2);
    assert_eq!(bits(first(record.samples())), 0x7fc0_0000);
    assert_eq!(bits(second(record.samples())), 0x4026_0419);
    assert_eq!(record.header().padding_value, Some(0x7FFF));

    // The same record with one non-padding inconsistent word 0x1FFF refuses
    // waveform-sign-bits: the word is not the padding value, so the
    // exemption cannot mask the refusal.
    let group = Group {
        channels: 1,
        samples: 2,
        frequency: "500",
        bits_allocated: 16,
        interpretation: "SS",
        data_vr: b"OW",
        data: vec![0xFF, 0x7F, 0xFF, 0x1F],
        padding: Some(0x7FFF),
        channel_items: vec![require(channel_item(
            &enc,
            "Ch0",
            12,
            Some("0.001"),
            Some("2.0"),
            Some("-1.5"),
        ))],
    };
    let error = refuse(read(EXPLICIT_VR_LE, &group));
    assert_eq!(error.code(), "waveform-sign-bits");
}

#[test]
fn ac13_an_uncalibrated_status_carries_the_channel_raw() {
    // The approved Channel Status ruling: a channel whose status contains
    // UNCALIBRATED is carried raw with an empty unit even when a full
    // calibration is present. Stored 1000 stays 1000.0 = 0x447a0000 and
    // stored 7 stays 7.0 = 0x40e00000, and the status rides the header.
    let enc = Enc::little();
    let mut group = raw_group(1, 2, vec![0xE8, 0x03, 0x07, 0x00]);
    group.channel_items = vec![require(channel_item_ext(
        &enc,
        "V1",
        16,
        Some("0.001"),
        Some("2.0"),
        Some("-1.5"),
        (Some("UNCALIBRATED"), None, None, None),
    ))];
    let record = require(read(EXPLICIT_VR_LE, &group));
    assert_eq!(first(&record.header().channels).unit, "");
    assert_eq!(
        first(&record.header().channels).status.as_deref(),
        Some("UNCALIBRATED")
    );
    assert_eq!(first(&record.header().channels).label, "V1");
    assert_eq!(bits(first(record.samples())), 0x447a_0000);
    assert_eq!(bits(second(record.samples())), 0x40e0_0000);
}

#[test]
fn ac14_the_classifier_covers_the_reviewed_sixteen_and_the_display_admits_five() {
    // packages/core/src/tid2010.ts lines 176 to 191. All sixteen reviewed
    // classes are waveform storage, 601.5 and a CT class are not.
    for uid in REVIEWED {
        assert!(is_waveform_storage(uid), "{uid}");
    }
    assert!(!is_waveform_storage(ULTRASOUND_WAVEFORM));
    assert!(!is_waveform_storage(CT_IMAGE));

    // Every admitted class reads the same valid instance successfully.
    let group = raw_group(1, 1, vec![0x01, 0x00]);
    for uid in ADMITTED {
        let record = require(read_as(EXPLICIT_VR_LE, uid, &group));
        assert_eq!(record.samples().len(), 1, "{uid}");
    }

    // A reviewed class outside the five refuses waveform-class with the
    // public class UID named, and nothing else.
    for uid in [RESPIRATORY, ECG_32BIT] {
        let error = refuse(read_as(EXPLICIT_VR_LE, uid, &group));
        assert_eq!(error.code(), "waveform-class", "{uid}");
        assert!(matches!(error, WaveformError::UnsupportedClass(class) if class == uid));
        assert!(error.to_string().contains(uid), "{uid}");
    }

    // An Ultrasound Waveform instance is not a reviewed waveform storage
    // class at all, so it is not offered the waveform route.
    let error = refuse(read_as(EXPLICIT_VR_LE, ULTRASOUND_WAVEFORM, &group));
    assert_eq!(error.code(), "waveform-class");
}

// ---------------------------------------------------------------------------
// Repair controls, from the independently reviewed root range-boundary and
// extra-controls contracts. Each refusal pairs with the positive or absent
// control that proves the refusal is not a parse or setup failure.
// ---------------------------------------------------------------------------

#[test]
fn repair_calibration_above_exact_f32_max_refuses_before_narrowing() {
    // Approved Scope1 requires the f64 result to lie within finite f32
    // range BEFORE narrowing. Exact MAX is 3.4028234663852886e38. This DS
    // exceeds it but a cast alone yields finite bits 0x7f7fffff, so the
    // refusal must fire on the f64 comparison.
    let enc = Enc::little();
    let mut group = raw_group(1, 1, vec![1, 0]);
    group.channel_items = vec![require(channel_item(
        &enc,
        "II",
        16,
        Some("3.40282347e38"),
        Some("1"),
        Some("0"),
    ))];
    let error = refuse(read(EXPLICIT_VR_LE, &group));
    assert_eq!(error.code(), "waveform-calibration");
}

#[test]
fn repair_calibration_below_exact_f32_max_narrows_to_f32_max_bits() {
    // Independent positive, separately reached even if the refusal above
    // fails. This DS is below exact f32::MAX and rounds to bits 0x7f7fffff.
    let enc = Enc::little();
    let mut group = raw_group(1, 1, vec![1, 0]);
    group.channel_items = vec![require(channel_item(
        &enc,
        "II",
        16,
        Some("3.40282346e38"),
        Some("1"),
        Some("0"),
    ))];
    let record = require(read(EXPLICIT_VR_LE, &group));
    assert_eq!(record.samples().len(), 1);
    assert_eq!(bits(first(record.samples())), 0x7f7f_ffff);
}

#[test]
fn repair_multi_component_status_stays_raw_and_is_joined() {
    // Channel Status is CS VM 1-n, so INVALID\UNCALIBRATED arrives as two
    // components. With full nonidentity calibration the channel stays raw:
    // stored 1000 keeps bits 0x447a0000, the unit is empty, and both
    // components are preserved joined.
    let enc = Enc::little();
    let mut group = raw_group(1, 1, vec![0xE8, 0x03]);
    group.channel_items = vec![require(channel_item_ext(
        &enc,
        "II",
        16,
        Some("0.001"),
        Some("2"),
        Some("-1.5"),
        (Some(r"INVALID\UNCALIBRATED"), None, None, None),
    ))];
    let record = require(read(EXPLICIT_VR_LE, &group));
    assert_eq!(bits(first(record.samples())), 0x447a_0000);
    assert_eq!(first(&record.header().channels).unit, "");
    assert_eq!(
        first(&record.header().channels).status.as_deref(),
        Some(r"INVALID\UNCALIBRATED")
    );
}

#[test]
fn repair_multi_component_status_reversed_order_stays_raw_and_is_joined() {
    // The same multi-value status in reversed component order: the raw
    // carrying and the joined preservation must not depend on order.
    let enc = Enc::little();
    let mut group = raw_group(1, 1, vec![0xE8, 0x03]);
    group.channel_items = vec![require(channel_item_ext(
        &enc,
        "II",
        16,
        Some("0.001"),
        Some("2"),
        Some("-1.5"),
        (Some(r"UNCALIBRATED\INVALID"), None, None, None),
    ))];
    let record = require(read(EXPLICIT_VR_LE, &group));
    assert_eq!(bits(first(record.samples())), 0x447a_0000);
    assert_eq!(first(&record.header().channels).unit, "");
    assert_eq!(
        first(&record.header().channels).status.as_deref(),
        Some(r"UNCALIBRATED\INVALID")
    );
}

#[test]
fn repair_present_empty_sensitivity_refuses_waveform_calibration() {
    // The sensitivity element is present but empty, alongside valid
    // companion calibration. Presence claims a calibration, so this refuses
    // rather than falling back to raw.
    let enc = Enc::little();
    let mut group = raw_group(1, 1, vec![1, 0]);
    group.channel_items = vec![require(channel_item(
        &enc,
        "II",
        16,
        Some(""),
        Some("1"),
        Some("0"),
    ))];
    let error = refuse(read(EXPLICIT_VR_LE, &group));
    assert_eq!(error.code(), "waveform-calibration");
}

#[test]
fn repair_present_multi_valued_sensitivity_refuses_waveform_calibration() {
    // A multi-valued DS sensitivity element is present but not one readable
    // scalar. The same refusal, with the element really on the wire.
    let enc = Enc::little();
    let mut group = raw_group(1, 1, vec![1, 0]);
    group.channel_items = vec![require(channel_item(
        &enc,
        "II",
        16,
        Some(r"0.001\0.002"),
        Some("1"),
        Some("0"),
    ))];
    let error = refuse(read(EXPLICIT_VR_LE, &group));
    assert_eq!(error.code(), "waveform-calibration");
}

#[test]
fn repair_absent_sensitivity_still_reads_raw_and_display_scale_stays_absent() {
    // Truly absent sensitivity is the legitimate raw positive, and the
    // optional top-level display scale stays absent.
    let group = raw_group(1, 1, vec![0xE8, 0x03]);
    let record = require(read(EXPLICIT_VR_LE, &group));
    assert_eq!(bits(first(record.samples())), 0x447a_0000);
    assert_eq!(first(&record.header().channels).unit, "");
    assert_eq!(first(&record.header().channels).status, None);
    assert_eq!(record.header().display_scale_mm_per_s, None);
}

#[test]
fn repair_present_overflowing_time_skew_cannot_erase_the_two_skew_conflict() {
    // Both skew forms are really on the wire; Time Skew's DS 1e999 parses
    // no finite value. Presence, not parse success, decides the conflict,
    // so this refuses waveform-skew instead of reading sample skew 10.
    let enc = Enc::little();
    let mut group = raw_group(1, 1, vec![1, 0]);
    group.channel_items = vec![require(channel_item_ext(
        &enc,
        "II",
        16,
        None,
        None,
        None,
        (None, Some("1e999"), Some("10"), None),
    ))];
    let error = refuse(read(EXPLICIT_VR_LE, &group));
    assert_eq!(error.code(), "waveform-skew");
}

#[test]
fn repair_present_overflowing_channel_offset_is_not_a_silent_zero() {
    // An overflowing Channel Offset with no skew must refuse, not default
    // to zero. A present empty offset refuses the same way.
    let enc = Enc::little();
    let mut group = raw_group(1, 1, vec![1, 0]);
    group.channel_items = vec![require(channel_item_ext(
        &enc,
        "II",
        16,
        None,
        None,
        None,
        (None, None, None, Some("1e999")),
    ))];
    let error = refuse(read(EXPLICIT_VR_LE, &group));
    assert_eq!(error.code(), "waveform-skew");

    let mut empty = raw_group(1, 1, vec![1, 0]);
    empty.channel_items = vec![require(channel_item_ext(
        &enc,
        "II",
        16,
        None,
        None,
        None,
        (None, None, None, Some("")),
    ))];
    let error = refuse(read(EXPLICIT_VR_LE, &empty));
    assert_eq!(error.code(), "waveform-skew");
}

#[test]
fn repair_valid_time_skew_with_offset_still_shifts_after_the_overflow_refusals() {
    // The valid retry beside the overflow refusals: Time Skew 0.02 s plus
    // Channel Offset 0.005 s puts the first sample at exactly 0.025 s, the
    // same independently computed f64 bit pattern as AC10's shifted case.
    let enc = Enc::little();
    let mut group = raw_group(1, 1, vec![1, 0]);
    group.channel_items = vec![require(channel_item_ext(
        &enc,
        "II",
        16,
        None,
        None,
        None,
        (None, Some("0.02"), None, Some("0.005")),
    ))];
    let record = require(read(EXPLICIT_VR_LE, &group));
    let offset_bits = first(&record.header().channels)
        .time_offset_seconds
        .to_bits();
    assert_eq!(offset_bits, 0x3f99_9999_9999_999a_u64);
}

#[test]
fn repair_top_level_fl_display_scale_is_preserved() {
    // PS3.3 C.10.9 and PS3.6: Waveform Data Display Scale 003A,0230 is a
    // top-level module attribute with FL VR, written here ahead of the
    // Waveform Sequence as literal 25f32 bytes. Ignoring the typed,
    // location-correct attribute cannot pass.
    let enc = Enc::little();
    let group = raw_group(1, 1, vec![1, 0]);
    let mut data_set = Vec::new();
    data_set.extend(require(enc.short(
        (0x0008, 0x0016),
        b"UI",
        &ui(GENERAL_ECG),
    )));
    data_set.extend(require(enc.short(
        (0x003A, 0x0230),
        b"FL",
        &enc.quad(25_f32.to_bits()),
    )));
    let group_item = require(waveform_group_item(&enc, &group));
    let sequence = require(enc.item(&group_item));
    data_set.extend(require(enc.long((0x5400, 0x0100), b"SQ", &sequence)));
    let bytes = require(part10(EXPLICIT_VR_LE, &data_set));
    let parsed = require(parse_part10(&bytes));
    let record = require(read_waveform(parsed.object()));
    assert_eq!(record.header().display_scale_mm_per_s, Some(25.0));
}

#[test]
fn ac11_label_falls_back_to_source_meaning_then_channel_n() {
    // The approved label order: Channel Label, then the Channel Source
    // Sequence item's Code Meaning, then Channel N. Channel 0 carries an
    // empty label and a source meaning, channel 1 carries neither, so both
    // fallbacks are observable in one record.
    let enc = Enc::little();
    let mut with_source = Vec::new();
    with_source.extend(require(enc.short((0x003A, 0x0203), b"SH", &text_pad(""))));
    let mut source_item = Vec::new();
    source_item.extend(require(enc.short(
        (0x0008, 0x0104),
        b"LO",
        &text_pad("Aileron"),
    )));
    let mut source_sequence = Vec::new();
    source_sequence.extend(require(enc.item(&source_item)));
    with_source.extend(require(enc.long((0x003A, 0x0208), b"SQ", &source_sequence)));
    with_source.extend(require(enc.short(
        (0x003A, 0x021A),
        b"US",
        &enc.words(16_u16),
    )));
    let mut unlabeled = Vec::new();
    unlabeled.extend(require(enc.short(
        (0x003A, 0x021A),
        b"US",
        &enc.words(16_u16),
    )));
    let mut group = raw_group(2, 1, vec![0x01, 0x00, 0x02, 0x00]);
    group.channel_items = vec![with_source, unlabeled];
    let record = require(read(EXPLICIT_VR_LE, &group));
    assert_eq!(record.header().channels.len(), 2);
    assert_eq!(first(&record.header().channels).label, "Aileron");
    assert_eq!(second(&record.header().channels).label, "Channel 2");
}
