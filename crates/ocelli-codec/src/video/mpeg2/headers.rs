//! MPEG-2 video headers and access units.
//!
//! Every syntax table and field width here is from Rec. ITU-T H.262 (02/2000),
//! which is ISO/IEC 13818-2:2000, the clause named beside each parser. The
//! 2012 edition asks for an ITU account to download, so a change it made to
//! these headers would not be seen here.

use crate::video::{
    ColourDescription, ColourSource, FrameSize, VideoError,
    bits::{Bits, Unit, units},
    table::{AccessUnit, StreamInfo},
};

/// Table 6-1 start code values.
mod code {
    pub(super) const PICTURE: u8 = 0x00;
    pub(super) const SLICE_LAST: u8 = 0xAF;
    pub(super) const SEQUENCE_HEADER: u8 = 0xB3;
    pub(super) const EXTENSION: u8 = 0xB5;
    pub(super) const GROUP: u8 = 0xB8;
    pub(super) const SYSTEM_FIRST: u8 = 0xB9;
}

/// Table 6-2 extension_start_code_identifier values.
mod extension {
    pub(super) const SEQUENCE: u32 = 0b0001;
    pub(super) const SEQUENCE_DISPLAY: u32 = 0b0010;
    pub(super) const PICTURE_CODING: u32 = 0b1000;
}

/// Table 6-12, picture_coding_type 001 is an intra-coded picture.
const INTRA: u32 = 0b001;
/// Table 6-14, picture_structure 01 is the top field and 10 the bottom
/// field. 11 is a frame picture and 00 is reserved.
const TOP_FIELD: u32 = 0b01;
const BOTTOM_FIELD: u32 = 0b10;

/// Whether a picture_structure is a field picture's, Table 6-14. The
/// reserved 00 is neither a field nor a frame.
fn is_field(structure: u32) -> bool {
    structure == TOP_FIELD || structure == BOTTOM_FIELD
}
/// 6.3.9, temporal_reference is a 10-bit count modulo 1024.
const TEMPORAL_REFERENCE_MODULUS: i64 = 1024;
/// The display count a picture header too short for its temporal_reference
/// is closed with, until [`place_stand_ins`] gives it its place. A real
/// count starts at a temporal_reference of at most 1023 and moves at most
/// 511 up or 512 down a picture, and each picture takes at least the four
/// bytes of its start code, so a real count falls from 1023 to `i64::MIN`
/// only over about 2^54 pictures, about 2^56 bytes. No stream this build
/// addresses is that long, so no real count nears this sentinel.
const STAND_IN: i64 = i64::MIN;

const STRUCTURE: &str = "MPEG-2 video";

/// The sequence header and its extensions, 6.2.2.1, 6.2.2.3 and 6.2.2.4.
#[derive(Debug, Default)]
struct Sequence {
    horizontal: u32,
    vertical: u32,
    extension: Option<(bool, u32, u32)>,
    /// low_delay of the sequence extension, 6.3.5, which 6.3.9 reads for
    /// the temporal_reference of a field pair.
    low_delay: bool,
    colour: Option<(u8, u8, u8)>,
}

impl Sequence {
    fn info(&self) -> Result<StreamInfo, VideoError> {
        let (progressive_sequence, horizontal_extension, vertical_extension) =
            self.extension.ok_or(VideoError::Unsupported {
                feature: "an ISO/IEC 11172-2 stream with no sequence_extension",
            })?;
        // 6.3.3: horizontal_size and vertical_size take their two high bits
        // from the extension. mb_width is ( horizontal_size + 15 ) / 16, and
        // mb_height is ( vertical_size + 15 ) / 16 for a progressive sequence
        // and 2 * ( ( vertical_size + 31 ) / 32 ) for frame pictures of an
        // interlaced one.
        let width = horizontal_extension << 12 | self.horizontal;
        let height = vertical_extension << 12 | self.vertical;
        let mb_height = if progressive_sequence {
            height.div_ceil(16)
        } else {
            2 * height.div_ceil(32)
        };
        Ok(StreamInfo {
            codec_string: None,
            coded_size: FrameSize {
                width: width.div_ceil(16) * 16,
                height: mb_height * 16,
            },
            visible_size: FrameSize { width, height },
            colour: self
                .colour
                .map(|(primaries, transfer, matrix)| ColourDescription {
                    code_point_source: ColourSource::SequenceDisplayExtension,
                    range_source: ColourSource::SequenceDisplayExtension,
                    colour_primaries: primaries.into(),
                    transfer_characteristics: transfer.into(),
                    matrix_coefficients: matrix.into(),
                    // H.262 has no range flag. Table 6-9 relates the samples to
                    // the analogue signals by Y = 219 * E'Y + 16 and
                    // Cb = 224 * E'PB + 128, the studio range.
                    full_range: false,
                }),
            code_points_signalled: self.colour.is_some(),
            interlaced: !progressive_sequence,
            reorder_frames: None,
        })
    }
}

/// 6.2.2.1, sequence_header after its start code.
fn sequence_header(data: &[u8], sequence: &mut Sequence) -> Result<(), VideoError> {
    let mut bits = Bits::plain(data, "MPEG-2 sequence header");
    sequence.horizontal = bits.bits(12)?;
    sequence.vertical = bits.bits(12)?;
    if sequence.horizontal == 0 || sequence.vertical == 0 {
        // 6.3.3: neither size value shall be zero.
        return Err(bits.malformed("a zero horizontal_size_value or vertical_size_value"));
    }
    Ok(())
}

/// An extension's Table 6-2 extension_start_code_identifier, and its bits
/// read on from after it under the name of that extension, so a short
/// extension's truncation names the extension it cut. An extension this
/// module does not read is named only as an extension.
fn extension_bits(data: &[u8]) -> Result<(u32, Bits<'_>), VideoError> {
    let identifier = Bits::plain(data, "MPEG-2 extension").bits(4)?;
    let name = match identifier {
        extension::SEQUENCE => "MPEG-2 sequence extension",
        extension::SEQUENCE_DISPLAY => "MPEG-2 sequence display extension",
        extension::PICTURE_CODING => "MPEG-2 picture coding extension",
        _ => "MPEG-2 extension",
    };
    let mut bits = Bits::plain(data, name);
    bits.bits(4)?;
    Ok((identifier, bits))
}

/// 6.2.2.3 and 6.2.2.4, the two sequence level extensions this module
/// reads. Any other extension is left alone.
fn sequence_extension(data: &[u8], sequence: &mut Sequence) -> Result<(), VideoError> {
    let (identifier, mut bits) = extension_bits(data)?;
    match identifier {
        extension::SEQUENCE => {
            bits.byte()?; // profile_and_level_indication
            let progressive_sequence = bits.flag()?;
            bits.bits(2)?; // chroma_format
            let horizontal = bits.bits(2)?;
            let vertical = bits.bits(2)?;
            bits.bits(12)?; // bit_rate_extension
            bits.flag()?; // marker_bit
            bits.bits(8)?; // vbv_buffer_size_extension
            sequence.low_delay = bits.flag()?;
            sequence.extension = Some((progressive_sequence, horizontal, vertical));
        }
        extension::SEQUENCE_DISPLAY => {
            bits.bits(3)?; // video_format
            if bits.flag()? {
                sequence.colour = Some((bits.byte()?, bits.byte()?, bits.byte()?));
            }
        }
        _ => {}
    }
    Ok(())
}

/// One coded frame of the current access unit: a frame picture, or the
/// field pictures of one coded frame, 6.1.1.4.
struct Picture {
    /// None when the picture header is too short to hold it.
    temporal_reference: Option<i64>,
    intra: bool,
    /// Whether the current picture's coding extension has been read.
    coding_extension: bool,
    /// The structure of each picture read so far, Table 6-14: one frame
    /// picture, or one or two field pictures.
    structures: Vec<u32>,
}

impl Picture {
    /// Whether the access unit holds one field picture and so may take the
    /// second field of its coded frame, 6.1.1.4.1.
    fn awaits_second_field(&self) -> bool {
        matches!(self.structures.as_slice(), [structure] if is_field(*structure))
    }
}

/// A picture header read after a lone field picture's slices, whose coding
/// extension decides whether it is that field's second field or opens the
/// next access unit.
struct Pending {
    prefix: usize,
    temporal_reference: Option<i64>,
    intra: bool,
}

fn malformed(reason: &'static str) -> VideoError {
    VideoError::Malformed {
        structure: STRUCTURE,
        reason,
    }
}

/// Splits an MPEG-2 video elementary stream into access units with their
/// display order, and reads the stream description from its first sequence
/// header and extensions.
///
/// An access unit is one coded frame, 6.1.1.4: a frame picture, or a pair
/// of field pictures of opposite parity, 6.1.1.4.1. A field picture that no
/// second field of its coded frame follows is an access unit of its own, so
/// a stream that lost one field still splits, and the session refuses that
/// sample and every sample decoded through it up to the next random access
/// point, plan item 1. The next picture is no second field when a sequence
/// header, a group header or the end of the stream comes first, when it is
/// a frame picture, when it is a field of the first field's parity,
/// 6.1.1.4.1, and, with low_delay 0, when it carries another
/// temporal_reference, because 6.3.9 gives the two fields of a coded frame
/// one. That picture then opens the next access unit, as a lone field is a
/// sample of its own in every container, MP4 included.
///
/// 6.3.1 puts a picture_coding_extension immediately after every
/// picture_header. A picture header that anything else follows, user data,
/// a slice, another extension, another header or the end of the stream, is
/// an access unit of its own from its prefix to the next header, whichever
/// picture came before it, and the picture layer refuses it by name when
/// it is decoded. A later coding extension is not read for it, so no field
/// pairs with it. A picture that a header follows before its slices is
/// likewise a sample of its own.
///
/// A picture header or coding extension too short to read is no reason to
/// fail the split, wherever its picture start code is found, mid-stream or
/// cut by the end of the stream. A header too short for its
/// temporal_reference becomes a stand-in that takes a count past every
/// real count of its group, [`place_stand_ins`]. While a group holds any
/// stand-in, every known frame of that group is refused by name, because
/// a stand-in's display position is unknown, and a group with no
/// stand-in keeps every index. The pictures after it count from the
/// picture before it. A coding extension too short for its
/// picture_structure
/// leaves the picture without one. Either way the picture is a sample of
/// its own and never dropped. A reserved picture_structure is no field
/// and awaits no second field. A short first sequence header or
/// extension, which the stream description is read from, still fails the
/// split, and so does a slice with no picture header before it, which
/// has no temporal_reference to order it by.
///
/// With low_delay 1, 6.3.9 gives the second field (N + K) % 1024 after a
/// big picture, where K counts the VBV re-examinations of C.7, which the
/// stream does not carry, and its NOTE 1 says the two fields then differ,
/// so no relation is checked. The syntax then cannot tell a lost first
/// field from a legal pair. After a lost first field at low_delay 1 the
/// splitter pairs fields from different coded frames until the stream
/// realigns at a frame picture, a header or two fields of one parity, and
/// nothing is refused here. 6.3.5 keeps B pictures out of a low_delay 1
/// sequence. Of 6.3.10's coding-type rule, which the picture layer applies
/// to a pair, only a P first field followed by an I second field breaks.
/// An I and P mispairing makes the P field a P second field after an I
/// first field, which 7.6.3.5 forbids same parity prediction, dual prime,
/// macroblocks with neither motion nor intra coding and skipped
/// macroblocks, each of which the picture layer refuses by name, so it is
/// usually refused. A P and P mispairing decodes, with a field from before
/// the lost one as its same parity reference, and nothing refuses it. An I
/// and I mispairing decodes as a frame woven from two coded frames' fields.
///
/// An access unit runs from a sequence header, a group of pictures header
/// or a picture header that is no second field, to the 0x000001 prefix of
/// the next one. The zero bytes before that prefix stay
/// in the access unit: 5.2.3 lets them be stuffing, and the last slice's
/// coded bits may end in them, so cutting them could cut the slice. Its
/// display position is its group, counted from the group of pictures
/// headers of 6.2.2.6, and its temporal_reference within the group, which
/// 6.3.9 says counts up by one per frame in display order modulo 1024.
pub(crate) fn access_units(es: &[u8]) -> Result<(Vec<AccessUnit>, StreamInfo), VideoError> {
    split(es).map(|(found, info, _)| (found, info))
}

/// [`access_units`], with whether each access unit's display position
/// depends on where a picture header too short for its temporal_reference
/// really displays, [`place_stand_ins`]. The session reads it for a stream
/// whose order comes from this splitter.
pub(crate) fn split(es: &[u8]) -> Result<(Vec<AccessUnit>, StreamInfo, Vec<bool>), VideoError> {
    let mut sequence = Sequence::default();
    // The description is the first sequence header's, 6.1.1.6 requiring every
    // repeat to carry the same values.
    let mut first_picture_seen = false;
    let mut found = Vec::new();
    let mut open: Option<usize> = None;
    let mut anchor: Option<usize> = None;
    let mut picture: Option<Picture> = None;
    let mut pending: Option<Pending> = None;
    // Whether the last unit was a picture header, whose coding extension
    // 6.3.1 puts next.
    let mut awaiting_coding = false;
    let mut group = 0u32;
    // The previous picture's temporal_reference in this group and its
    // unwrapped display count.
    let mut previous: Option<(i64, i64)> = None;
    // Which header the next extension follows.
    let mut after_sequence_header = false;
    let all: Vec<Unit> = units(es).collect();
    for (index, unit) in all.iter().enumerate() {
        let Some(value) = es.get(unit.payload).copied() else {
            continue;
        };
        // The unit's 0x000001 prefix, three bytes before its value.
        let prefix = unit
            .payload
            .checked_sub(3)
            .ok_or_else(|| malformed("a start code with no prefix"))?;
        // The unit's body runs to the next prefix, with the zero bytes before
        // it, which may be the last fields of a header, 5.2.3.
        let body_end = all
            .get(index + 1)
            .and_then(|next| next.payload.checked_sub(3))
            .unwrap_or(es.len());
        let body = es.get(unit.payload + 1..body_end).unwrap_or_default();
        // An extension too short for its identifier is no coding
        // extension.
        let identifier = if value == code::EXTENSION {
            extension_bits(body).ok().map(|(identifier, _)| identifier)
        } else {
            None
        };
        // 6.3.1: a picture_header is followed immediately by its
        // picture_coding_extension. Only that unit is read as the
        // picture's coding extension. A picture without one is an access
        // unit of its own, which the picture layer refuses when it is
        // decoded.
        let coding_due = std::mem::take(&mut awaiting_coding);
        if coding_due && identifier != Some(extension::PICTURE_CODING) {
            without_coding_extension(
                &mut found,
                &mut open,
                &mut anchor,
                &mut picture,
                &mut pending,
                &mut previous,
                group,
            )?;
        }
        let starts_unit = matches!(value, code::SEQUENCE_HEADER | code::GROUP | code::PICTURE);
        let second_field =
            value == code::PICTURE && picture.as_ref().is_some_and(Picture::awaits_second_field);
        // A picture that a header follows is complete, or cut short, which
        // the picture layer refuses when it is decoded. Either way it ends
        // its access unit, unless the header is a second field's.
        if starts_unit && picture.is_some() && !second_field {
            close(
                &mut found,
                &mut open,
                &mut anchor,
                &mut picture,
                &mut previous,
                group,
                prefix,
            )?;
        }
        if open.is_none() {
            open = Some(prefix);
        }
        match value {
            code::SEQUENCE_HEADER => {
                if !first_picture_seen {
                    sequence_header(body, &mut sequence)?;
                }
                after_sequence_header = true;
            }
            code::EXTENSION => {
                if after_sequence_header {
                    // The stream's description is read from the first
                    // sequence extension, so a short one refuses it.
                    if !first_picture_seen {
                        sequence_extension(body, &mut sequence)?;
                    }
                } else if let Some(second) = pending.take() {
                    // A coding extension too short for its picture_structure
                    // leaves its picture header without one.
                    let Some(structure) = coding_structure(body) else {
                        pending = Some(second);
                        without_coding_extension(
                            &mut found,
                            &mut open,
                            &mut anchor,
                            &mut picture,
                            &mut pending,
                            &mut previous,
                            group,
                        )?;
                        continue;
                    };
                    let first = picture
                        .as_ref()
                        .and_then(|current| current.structures.first().copied())
                        .ok_or_else(|| malformed("a second field with no first field"))?;
                    // A frame picture, a reserved picture_structure, a field
                    // of the first field's parity, 6.1.1.4.1, or at low_delay
                    // 0 a field of another temporal_reference, 6.3.9, is no
                    // second field of the open coded frame. The lone field is
                    // then an access unit of its own, and the new picture
                    // opens the next.
                    let same_parity = structure == first;
                    let other_reference = !sequence.low_delay
                        && picture.as_ref().is_some_and(|current| {
                            current.temporal_reference != second.temporal_reference
                        });
                    if !is_field(structure) || same_parity || other_reference {
                        close(
                            &mut found,
                            &mut open,
                            &mut anchor,
                            &mut picture,
                            &mut previous,
                            group,
                            second.prefix,
                        )?;
                        picture = Some(Picture {
                            temporal_reference: second.temporal_reference,
                            intra: second.intra,
                            coding_extension: true,
                            structures: vec![structure],
                        });
                        open = Some(second.prefix);
                        anchor = Some(second.prefix);
                    } else if let Some(current) = picture.as_mut() {
                        current.structures.push(structure);
                        current.coding_extension = true;
                    }
                } else if let Some(current) = picture.as_mut()
                    && coding_due
                    && identifier == Some(extension::PICTURE_CODING)
                    && !current.coding_extension
                {
                    // A coding extension too short for its picture_structure
                    // leaves the picture with none, an access unit of its own.
                    if let Some(structure) = coding_structure(body) {
                        current.structures.push(structure);
                        current.coding_extension = true;
                    }
                }
            }
            code::GROUP => {
                // A group header before the first picture opens group 0.
                if picture.is_some() || !found.is_empty() {
                    group = group
                        .checked_add(1)
                        .ok_or_else(|| malformed("too many groups of pictures"))?;
                }
                previous = None;
                after_sequence_header = false;
            }
            code::PICTURE => {
                if sequence.horizontal == 0 {
                    return Err(malformed("a picture before any sequence header"));
                }
                first_picture_seen = true;
                after_sequence_header = false;
                // 6.2.3: temporal_reference u(10), picture_coding_type u(3).
                // A header too short for them is still a picture, an access
                // unit of its own that the picture layer refuses, and its
                // coding extension is not read.
                let mut bits = Bits::plain(body, "MPEG-2 picture header");
                let header = bits
                    .bits(10)
                    .and_then(|reference| Ok((i64::from(reference), bits.bits(3)? == INTRA)))
                    .ok();
                awaiting_coding = header.is_some();
                let temporal_reference = header.map(|(reference, _)| reference);
                let intra = header.is_some_and(|(_, intra)| intra);
                if second_field && header.is_none() {
                    // No second field: the lone field closes at this
                    // header's prefix.
                    close(
                        &mut found,
                        &mut open,
                        &mut anchor,
                        &mut picture,
                        &mut previous,
                        group,
                        prefix,
                    )?;
                    picture = Some(Picture {
                        temporal_reference,
                        intra,
                        coding_extension: false,
                        structures: Vec::new(),
                    });
                    open = Some(prefix);
                    anchor = Some(prefix);
                } else if second_field {
                    // Its coding extension decides whether it is the second
                    // field of the open access unit.
                    pending = Some(Pending {
                        prefix,
                        temporal_reference,
                        intra,
                    });
                } else {
                    picture = Some(Picture {
                        temporal_reference,
                        intra,
                        coding_extension: false,
                        structures: Vec::new(),
                    });
                    anchor = Some(prefix);
                }
            }
            0x01..=code::SLICE_LAST => {
                // A slice belongs to the picture before it, 6.2.3, so with
                // no picture there is no access unit to put it in.
                if picture.is_none() {
                    return Err(malformed("a slice with no picture header before it"));
                }
            }
            code::SYSTEM_FIRST..=0xFF => {
                return Err(malformed(
                    "a system start code inside a video elementary stream",
                ));
            }
            _ => {}
        }
    }
    if awaiting_coding {
        without_coding_extension(
            &mut found,
            &mut open,
            &mut anchor,
            &mut picture,
            &mut pending,
            &mut previous,
            group,
        )?;
    }
    // The last picture runs to the end of the stream. One cut short there
    // is a final access unit that the picture layer refuses.
    if picture.is_some() {
        close(
            &mut found,
            &mut open,
            &mut anchor,
            &mut picture,
            &mut previous,
            group,
            es.len(),
        )?;
    }
    let unknown = place_stand_ins(&mut found)?;
    Ok((found, sequence.info()?, unknown))
}

/// Places the access units of a picture header too short for its
/// temporal_reference, each group of pictures at a time, and returns for
/// each access unit whether its display position depends on where they
/// really display.
///
/// 6.3.9's simple specification, for low_delay 0, counts temporal_reference
/// up by one per frame in display order, from zero after a group of
/// pictures header, and only that header anchors the count. A stand-in
/// never takes a value its group's known counts leave open, in any group,
/// headed or not: a frame lost mid-group, as B-frame thinning or a lost
/// PES packet loses one, leaves a gap the syntax cannot tell from a real
/// one, and a stand-in placed in it shifts every known frame above it one
/// place late without a flag. Each stand-in instead takes a count past
/// its group's highest known one, one apart, so its value is unique and
/// past every real count of the group, and the picture layer refuses it
/// wherever it sits, because it is a header too short for its
/// picture_coding_type. A known frame's index depends on where a stand-in
/// could really sit, so only known frames are marked. While a group holds
/// any stand-in the zero anchor of 6.3.9 is never trusted, headed or not:
/// a stand-in coded before a known reference of its group cannot display
/// past that reference, 6.1.1.11, so its count can sit below zero, as a
/// lost leading B1023 does, or between the known counts, and a group
/// whose header does not anchor its counts, as a remux that inserts
/// headers without resetting temporal_reference, or a group with no
/// header, group 0 included, has no anchored bottom at all. The marking
/// therefore starts from the group's lowest known count minus the
/// stand-ins, which every known count of the group sits above, so every
/// known frame of a group that holds a stand-in is marked, and refused by
/// name when it is asked for. A group with no stand-in keeps every index.
fn place_stand_ins(found: &mut [AccessUnit]) -> Result<Vec<bool>, VideoError> {
    let mut unknown = vec![false; found.len()];
    let mut from = 0;
    while from < found.len() {
        let group = found.get(from).map_or(0, |unit| unit.order.0);
        let to = found
            .iter()
            .skip(from)
            .position(|unit| unit.order.0 != group)
            .map_or(found.len(), |length| from + length);
        let units = found.get_mut(from..to).unwrap_or_default();
        let mut known: Vec<i64> = units
            .iter()
            .map(|unit| unit.order.1)
            .filter(|&count| count != STAND_IN)
            .collect();
        known.sort_unstable();
        let length = i64::try_from(units.len()).map_err(|_| malformed("too many access units"))?;
        let stand_ins =
            length - i64::try_from(known.len()).map_err(|_| malformed("too many access units"))?;
        if stand_ins > 0 {
            let (lowest, highest) = (known.first().copied(), known.last().copied());
            // A stand-in never takes a value the group's known counts
            // leave open, headed or not. A frame lost mid-group, as
            // B-frame thinning or a lost PES packet loses one, leaves a
            // gap the syntax cannot tell from a real one, and a stand-in
            // placed in it shifts every known frame above it one place
            // late without a flag. Each stand-in takes a count past the
            // group's highest known one instead, one apart.
            let highest = highest.unwrap_or(0);
            let mut next = highest;
            for unit in units.iter_mut().filter(|unit| unit.order.1 == STAND_IN) {
                next = next
                    .checked_add(1)
                    .ok_or_else(|| malformed("a display count past this build's range"))?;
                unit.order.1 = next;
            }
            // While a group holds any stand-in, no known frame's index is
            // safe, headed or not. 6.3.9's zero anchor does not bound a
            // stand-in: a stand-in coded before a known reference of its
            // group cannot display past that reference, 6.1.1.11, so its
            // count can sit below zero, as a lost leading B1023 does, or
            // between the known counts. A group whose own counts wrap
            // below 0, as a remux that inserts headers without resetting
            // temporal_reference wraps through the modulus every 1024
            // frames, has told us its header does not anchor them, and a
            // group with no header, group 0 included, has no anchored
            // bottom at all. The marking therefore starts from the lowest
            // known count minus the stand-ins, which every known count of
            // the group sits above, so every known frame of a group that
            // holds a stand-in is marked, and a frame lost to the end of
            // the stream or to a splice can sit below every known count
            // and shift the lowest one too.
            let start = lowest.unwrap_or(0).saturating_sub(stand_ins);
            let open = |first: i64, last: i64| {
                (first..=last).filter(|value| known.binary_search(value).is_err())
            };
            let lowest_open = open(start, highest.saturating_add(1)).next();
            // The stand-ins, past `highest`, are refused for their own
            // headers, so only known frames are marked.
            for (unit, flag) in units
                .iter()
                .zip(unknown.get_mut(from..to).unwrap_or_default())
            {
                *flag =
                    unit.order.1 <= highest && lowest_open.is_some_and(|open| unit.order.1 > open);
            }
        }
        from = to;
    }
    Ok(unknown)
}

/// picture_structure of a picture_coding_extension, 6.2.3.1, after its
/// four f_code values and intra_dc_precision, or None when the extension
/// is too short to hold it.
fn coding_structure(body: &[u8]) -> Option<u32> {
    let (_, mut bits) = extension_bits(body).ok()?;
    bits.bits(16).ok()?; // f_code[0][0] to f_code[1][1]
    bits.bits(2).ok()?; // intra_dc_precision
    bits.bits(2).ok()
}

/// 6.3.1's picture_header with no picture_coding_extension after it. A
/// pending picture header after a lone field cannot be that field's
/// second field, so the lone field closes at its prefix and the header
/// opens an access unit of its own. Either way the picture keeps no
/// structure, so no field pairs with it, and the next header closes it.
fn without_coding_extension(
    found: &mut Vec<AccessUnit>,
    open: &mut Option<usize>,
    anchor: &mut Option<usize>,
    picture: &mut Option<Picture>,
    pending: &mut Option<Pending>,
    previous: &mut Option<(i64, i64)>,
    group: u32,
) -> Result<(), VideoError> {
    if let Some(second) = pending.take() {
        close(found, open, anchor, picture, previous, group, second.prefix)?;
        *picture = Some(Picture {
            temporal_reference: second.temporal_reference,
            intra: second.intra,
            coding_extension: false,
            structures: Vec::new(),
        });
        *open = Some(second.prefix);
        *anchor = Some(second.prefix);
    }
    Ok(())
}

fn close(
    found: &mut Vec<AccessUnit>,
    open: &mut Option<usize>,
    anchor: &mut Option<usize>,
    picture: &mut Option<Picture>,
    previous: &mut Option<(i64, i64)>,
    group: u32,
    end: usize,
) -> Result<(), VideoError> {
    let missing = VideoError::Malformed {
        structure: STRUCTURE,
        reason: "an access unit with no picture",
    };
    let start = open.take().ok_or(missing)?;
    let current = picture.take().ok_or(missing)?;
    let anchor = anchor.take().ok_or(missing)?;
    // 6.3.9: the display count advances by temporal_reference modulo 1024.
    // Decode order is never more than half the modulus from display order,
    // so the difference is taken in -512 to 511.
    // A picture header too short for its temporal_reference is marked as a
    // stand-in, which `place_stand_ins` places once its group is known. It
    // leaves `previous` alone, so the pictures after it count from the
    // picture before it.
    let Some(temporal_reference) = current.temporal_reference else {
        found.push(AccessUnit {
            range: start..end,
            anchor,
            order: (group, STAND_IN),
            random_access: false,
            no_output_of_prior_pics: false,
            no_rasl_output: false,
        });
        return Ok(());
    };
    let count = match *previous {
        None => temporal_reference,
        Some((reference, count)) => {
            let half = TEMPORAL_REFERENCE_MODULUS / 2;
            let step = (temporal_reference - reference + half)
                .rem_euclid(TEMPORAL_REFERENCE_MODULUS)
                - half;
            count + step
        }
    };
    *previous = Some((temporal_reference, count));
    found.push(AccessUnit {
        range: start..end,
        anchor,
        order: (group, count),
        // An intra-coded picture needs no other picture to decode.
        random_access: current.intra,
        no_output_of_prior_pics: false,
        no_rasl_output: false,
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{Sequence, access_units, malformed, split};
    use crate::video::mpeg2::picture::Frame;
    use crate::video::mpeg2::session::Mpeg2Session;
    use crate::video::{FrameSize, VideoCodec, VideoError, bits::Writer, demux};

    /// 6.3.3: for an interlaced sequence, progressive_sequence 0, mb_height
    /// for frame pictures is 2 * ( ( vertical_size + 31 ) / 32 ). A 64 by 72
    /// sequence is 2 * 3 = 6 macroblock rows, coded 96 high, where a
    /// progressive one would be ( 72 + 15 ) / 16 = 5 rows and 80.
    #[test]
    fn interlaced_mb_height_follows_6_3_3() -> Result<(), VideoError> {
        let mut sequence = Sequence {
            horizontal: 64,
            vertical: 72,
            extension: Some((false, 0, 0)),
            low_delay: false,
            colour: None,
        };
        let interlaced = sequence.info()?;
        assert_eq!(
            interlaced.coded_size,
            FrameSize {
                width: 64,
                height: 96
            }
        );
        assert!(interlaced.interlaced);
        sequence.extension = Some((true, 0, 0));
        assert_eq!(
            sequence.info()?.coded_size,
            FrameSize {
                width: 64,
                height: 80
            }
        );
        Ok(())
    }

    /// A start code, Table 6-1, then the bits.
    fn unit(code: u8, writer: &Writer) -> Vec<u8> {
        let mut out = vec![0, 0, 1, code];
        out.extend(writer.bytes());
        out
    }

    /// sequence_header 6.2.2.1 for 16 by 32 at frame_rate_code 3 and
    /// sequence_extension 6.2.2.3, interlaced, progressive_sequence 0, with
    /// the low_delay given.
    fn sequence_with(low_delay: bool) -> Vec<u8> {
        let mut header = Writer::default();
        header
            .u(12, 16)
            .u(12, 32)
            .u(4, 1)
            .u(4, 3)
            .u(18, 1)
            .flag(true)
            .u(10, 1);
        header.flag(false).flag(false).flag(false);
        let mut extension = Writer::default();
        extension
            .u(4, 0b0001)
            .u(8, 0x48)
            .flag(false)
            .u(2, 1)
            .u(2, 0)
            .u(2, 0);
        extension
            .u(12, 0)
            .flag(true)
            .u(8, 0)
            .flag(low_delay)
            .u(2, 0)
            .u(5, 0);
        [unit(0xB3, &header), unit(0xB5, &extension)].concat()
    }

    /// The sequence of the tests, low_delay 0.
    fn sequence() -> Vec<u8> {
        sequence_with(false)
    }

    /// One picture: picture_header 6.2.3 of an I picture with the
    /// temporal_reference given, picture_coding_extension 6.2.3.1 with the
    /// given picture_structure, and one slice whose payload ends in the
    /// bytes given.
    fn picture(temporal_reference: u64, picture_structure: u64, tail: &[u8]) -> Vec<u8> {
        picture_type(temporal_reference, 0b001, picture_structure, tail)
    }

    /// One picture of Table 6-12's picture_coding_type given.
    fn picture_type(
        temporal_reference: u64,
        coding_type: u64,
        picture_structure: u64,
        tail: &[u8],
    ) -> Vec<u8> {
        let mut picture = Writer::default();
        picture
            .u(10, temporal_reference)
            .u(3, coding_type)
            .u(16, 0xFFFF)
            .flag(false);
        [
            unit(0x00, &picture),
            coding_extension(picture_structure),
            slice_unit(),
            tail.to_vec(),
        ]
        .concat()
    }

    /// picture_coding_extension 6.2.3.1 with the picture_structure given.
    /// A frame picture carries frame_pred_frame_dct 1, which 6.3.10 reads
    /// beside the dct_type it would otherwise code, and chroma_420_type
    /// and progressive_frame 1, as a frame picture of a 4:2:0 sequence
    /// carries them. A field picture carries the three clear.
    fn coding_extension(picture_structure: u64) -> Vec<u8> {
        let frame = picture_structure == 0b11;
        let mut coding = Writer::default();
        coding
            .u(4, 0b1000)
            .u(16, 0xFFFF)
            .u(2, 0)
            .u(2, picture_structure);
        // top_field_first, concealment_motion_vectors, q_scale_type,
        // intra_vlc_format, alternate_scan and repeat_first_field clear.
        coding
            .flag(false)
            .flag(frame)
            .flag(false)
            .flag(false)
            .flag(false)
            .flag(false)
            .flag(false)
            .flag(frame);
        coding.flag(frame).flag(false);
        unit(0xB5, &coding)
    }

    /// One slice, 6.2.4, its quantiser_scale_code and payload.
    fn slice_unit() -> Vec<u8> {
        let mut slice = Writer::default();
        slice.u(5, 1).flag(false).u(8, 0x80);
        unit(0x01, &slice)
    }

    /// One slice of the macroblock row given, 6.2.4: quantiser_scale_code
    /// 1, extra_bit_slice 0, and one macroblock whose six blocks each code
    /// a DC of zero and an end of block, Table B.12's size 0 for the four
    /// luminance blocks and Table B.13's for the two chrominance ones, so
    /// the row decodes uniform at 128. The macroblock_address_increment
    /// is 1 and the macroblock_type is the coding type's intra row,
    /// Table B.2's 1 and Tables B.3 and B.4's 00011.
    fn slice_row(row: u8, coding: u64) -> Vec<u8> {
        let mut slice = Writer::default();
        slice.u(5, 1).flag(false);
        slice.flag(true);
        if coding == 0b001 {
            slice.flag(true);
        } else {
            slice.u(5, 0b00011);
        }
        for _ in 0..4 {
            slice.u(3, 0b100).u(2, 0b10);
        }
        for _ in 0..2 {
            slice.u(2, 0b00).u(2, 0b10);
        }
        unit(row, &slice)
    }

    /// One frame picture of Table 6-12's coding type given, whose two
    /// macroblock rows each hold the decodable intra macroblock of
    /// [`slice_row`], so the picture decodes uniform at 128. The picture
    /// header carries what 6.2.3 reads for the coding type: the
    /// full_pel_forward_vector 0 and forward_f_code 111 of a P picture
    /// and the backward pair of a B picture too.
    fn decodable_frame(temporal_reference: u64, coding: u64) -> Vec<u8> {
        let mut header = Writer::default();
        header.u(10, temporal_reference).u(3, coding).u(16, 0xFFFF);
        match coding {
            0b010 => {
                header.flag(false).u(3, 0b111);
            }
            0b011 => {
                header.flag(false).u(3, 0b111).flag(false).u(3, 0b111);
            }
            _ => {}
        }
        header.flag(false);
        [
            unit(0x00, &header),
            coding_extension(0b11),
            slice_row(1, coding),
            slice_row(2, coding),
        ]
        .concat()
    }

    /// 6.1.1.4.1: two field pictures of opposite parity are one coded
    /// frame, so a top and a bottom field read as one access unit spanning
    /// both, and a frame picture after them as the next. Table 6-14: 11 is
    /// a frame picture, 01 the top field and 10 the bottom.
    #[test]
    fn a_field_pair_is_one_access_unit() -> Result<(), VideoError> {
        let first = [sequence(), picture(0, 0b01, &[]), picture(0, 0b10, &[])].concat();
        let stream = [first.as_slice(), &picture(1, 0b11, &[])].concat();
        let (found, info) = access_units(&stream)?;
        assert!(info.interlaced);
        assert_eq!(found.len(), 2);
        assert_eq!(
            found.first().map(|unit| unit.range.clone()),
            Some(0..first.len())
        );
        assert_eq!(found.first().map(|unit| unit.order), Some((0, 0)));
        assert_eq!(found.get(1).map(|unit| unit.order), Some((0, 1)));
        Ok(())
    }

    /// The number of pictures each access unit holds, counted by its
    /// picture start codes.
    fn picture_counts(stream: &[u8]) -> Result<Vec<usize>, VideoError> {
        let (found, _) = access_units(stream)?;
        Ok(found
            .iter()
            .map(|unit| {
                stream
                    .get(unit.range.clone())
                    .unwrap_or_default()
                    .windows(4)
                    .filter(|window| *window == [0, 0, 1, 0])
                    .count()
            })
            .collect())
    }

    /// 6.1.1.4.1: field pictures occur in pairs. A field that no field of
    /// the other parity follows, because a sequence header, a frame picture
    /// or the end of the stream comes first, is an access unit of its own,
    /// so the stream still splits and the session refuses that sample.
    #[test]
    fn a_lone_field_is_an_access_unit_of_its_own() -> Result<(), VideoError> {
        let lone_at_end = [sequence(), picture(0, 0b11, &[]), picture(1, 0b01, &[])].concat();
        assert_eq!(picture_counts(&lone_at_end)?, [1, 1]);
        let lone_before_header = [
            sequence(),
            picture(0, 0b10, &[]),
            sequence(),
            picture(0, 0b11, &[]),
        ]
        .concat();
        assert_eq!(picture_counts(&lone_before_header)?, [1, 1]);
        let frame_after_field = [sequence(), picture(0, 0b01, &[]), picture(1, 0b11, &[])].concat();
        assert_eq!(picture_counts(&frame_after_field)?, [1, 1]);
        let (found, _) = access_units(&frame_after_field)?;
        assert_eq!(
            found.iter().map(|unit| unit.order).collect::<Vec<_>>(),
            [(0, 0), (0, 1)]
        );
        let pair = [sequence(), picture(0, 0b01, &[]), picture(0, 0b10, &[])].concat();
        assert_eq!(picture_counts(&pair)?, [2]);
        Ok(())
    }

    /// 6.1.1.4.1: the second field of a pair is of the other parity, so a
    /// top field that another top field follows lost its bottom field. The
    /// lone top field is an access unit of its own and the next top field
    /// opens the next, which its bottom field completes.
    #[test]
    fn a_field_of_the_first_fields_parity_opens_the_next_access_unit() -> Result<(), VideoError> {
        let lost_bottom = [
            sequence(),
            picture(0, 0b01, &[]),
            picture(0, 0b10, &[]),
            picture(1, 0b01, &[]),
            picture(2, 0b01, &[]),
            picture(2, 0b10, &[]),
        ]
        .concat();
        assert_eq!(picture_counts(&lost_bottom)?, [2, 1, 2]);
        let (found, _) = access_units(&lost_bottom)?;
        assert_eq!(
            found.iter().map(|unit| unit.order).collect::<Vec<_>>(),
            [(0, 0), (0, 1), (0, 2)]
        );
        let twice = [sequence(), picture(0, 0b01, &[]), picture(0, 0b01, &[])].concat();
        assert_eq!(picture_counts(&twice)?, [1, 1]);
        Ok(())
    }

    /// 6.3.9's simple specification, for low_delay 0, gives the two fields
    /// of a coded frame one temporal_reference. A stream that lost a top
    /// field puts the bottom field of frame 1 before the top field of frame
    /// 2, so a bottom field that a top field of another temporal_reference
    /// follows is an access unit of its own, and the top field opens the
    /// next.
    #[test]
    fn a_field_of_another_temporal_reference_opens_the_next_access_unit_at_low_delay_0()
    -> Result<(), VideoError> {
        let lost_top = [
            sequence(),
            picture(0, 0b01, &[]),
            picture(0, 0b10, &[]),
            picture(1, 0b10, &[]),
            picture(2, 0b01, &[]),
            picture(2, 0b10, &[]),
        ]
        .concat();
        assert_eq!(picture_counts(&lost_top)?, [2, 1, 2]);
        let (found, _) = access_units(&lost_top)?;
        assert_eq!(
            found.iter().map(|unit| unit.order).collect::<Vec<_>>(),
            [(0, 0), (0, 1), (0, 2)]
        );
        Ok(())
    }

    /// A picture_header 6.2.3 alone, an I picture at the
    /// temporal_reference given.
    fn picture_header(temporal_reference: u64) -> Vec<u8> {
        let mut header = Writer::default();
        header
            .u(10, temporal_reference)
            .u(3, 0b001)
            .u(16, 0xFFFF)
            .flag(false);
        unit(0x00, &header)
    }

    /// 6.3.1: "each picture_header() shall be followed immediately by a
    /// picture_coding_extension()". A picture header that a user data
    /// start code, Table 6-1's B2, a slice start code, a quant matrix
    /// extension, Table 6-2's 0011, or the end of the stream follows instead
    /// is an access unit of its own, from its prefix to the next header,
    /// which the picture layer refuses when it is decoded. That holds for
    /// the first picture, for a picture after a frame picture and for a
    /// picture after a lone field, which it does not complete. A coding
    /// extension that comes later, here a bottom field's, is not read, so
    /// the top field after it is not its second field.
    #[test]
    fn a_picture_header_with_no_coding_extension_after_it_is_an_access_unit_of_its_own()
    -> Result<(), VideoError> {
        let mut user_data = Writer::default();
        user_data.u(8, 0x55);
        let mut quant = Writer::default();
        quant
            .u(4, 0b0011)
            .flag(false)
            .flag(false)
            .flag(false)
            .flag(false);
        let bottom = [coding_extension(0b10), slice_unit()].concat();
        let next = picture(1, 0b01, &[]);
        for (path, before, units_before) in [
            ("the first picture", sequence(), 0),
            (
                "after a frame picture",
                [sequence(), picture(0, 0b11, &[])].concat(),
                1,
            ),
            (
                "after a lone field",
                [sequence(), picture(0, 0b01, &[])].concat(),
                1,
            ),
        ] {
            for (case, broken, after) in [
                (
                    "user data",
                    [picture_header(1), unit(0xB2, &user_data), bottom.clone()].concat(),
                    next.clone(),
                ),
                (
                    "a slice",
                    [picture_header(1), slice_unit()].concat(),
                    next.clone(),
                ),
                (
                    "a quant matrix extension",
                    [picture_header(1), unit(0xB5, &quant), bottom.clone()].concat(),
                    next.clone(),
                ),
                ("the end of the stream", picture_header(1), Vec::new()),
            ] {
                let stream = [before.as_slice(), &broken, &after].concat();
                let (found, _) = access_units(&stream)?;
                let expected = units_before + 1 + usize::from(!after.is_empty());
                assert_eq!(found.len(), expected, "{path}, {case}");
                let start = if units_before == 0 { 0 } else { before.len() };
                assert_eq!(
                    found.get(units_before).map(|unit| unit.range.clone()),
                    Some(start..before.len() + broken.len()),
                    "{path}, {case}"
                );
            }
        }
        Ok(())
    }

    /// 6.1.1.4.1: a coded frame is one frame picture or two field pictures,
    /// so a completed pair takes no third field. At low_delay 1, where
    /// 6.3.9 lets a pair carry two temporal_references, a top and bottom
    /// pair followed by a bottom and top pair splits into two pairs.
    #[test]
    fn a_completed_pair_takes_no_third_field() -> Result<(), VideoError> {
        let stream = [
            sequence_with(true),
            picture(0, 0b01, &[]),
            picture(0, 0b10, &[]),
            picture(1, 0b10, &[]),
            picture(1, 0b01, &[]),
        ]
        .concat();
        assert_eq!(picture_counts(&stream)?, [2, 2]);
        Ok(())
    }

    /// 6.3.9's general specification: with low_delay 1 a big picture's
    /// second field carries (N + K) % 1024, K the VBV re-examinations of
    /// C.7, and its NOTE 1 says the two fields' temporal_reference then
    /// differ. The stream does not carry K, so a pair whose second field
    /// carries another temporal_reference is one access unit.
    #[test]
    fn a_low_delay_pair_may_carry_two_temporal_references() -> Result<(), VideoError> {
        let pair = [
            sequence_with(true),
            picture(0, 0b01, &[]),
            picture(3, 0b10, &[]),
        ]
        .concat();
        assert_eq!(picture_counts(&pair)?, [2]);
        Ok(())
    }

    /// A short sequence extension's truncation names its own extension,
    /// Table 6-2's identifier: a sequence_extension, 6.2.2.3, cut after its
    /// identifier and profile_and_level_indication. The stream's
    /// description is read from it, so it refuses the stream.
    #[test]
    fn a_short_sequence_extension_is_named_by_its_own_extension() {
        let mut header = Writer::default();
        header
            .u(12, 16)
            .u(12, 32)
            .u(4, 1)
            .u(4, 3)
            .u(18, 1)
            .flag(true)
            .u(10, 1);
        header.flag(false).flag(false).flag(false);
        let mut short_sequence = Writer::default();
        short_sequence.u(4, 0b0001).u(8, 0x48).u(4, 0);
        let stream = [unit(0xB3, &header), unit(0xB5, &short_sequence)].concat();
        assert_eq!(
            access_units(&stream).err(),
            Some(VideoError::Truncated {
                structure: "MPEG-2 sequence extension"
            })
        );
    }

    /// A picture that the end of the stream cuts inside its picture header,
    /// 6.2.3, or inside its picture_coding_extension, 6.2.3.1, is a final
    /// access unit of its own, from its prefix to the end, after a frame
    /// picture and after a lone field alike. The split never fails and
    /// never drops it. The picture layer refuses it when it is decoded.
    #[test]
    fn a_picture_cut_inside_its_headers_is_a_final_access_unit() -> Result<(), VideoError> {
        // One byte of picture header, too short for temporal_reference.
        let cut_header = vec![0x00, 0x00, 0x01, 0x00, 0x00];
        // A coding extension cut after its identifier and first f_code.
        let mut short_coding = Writer::default();
        short_coding.u(4, 0b1000).u(4, 0xF);
        let cut_coding = [picture_header(1), unit(0xB5, &short_coding)].concat();
        for (path, before) in [
            (
                "after a frame picture",
                [sequence(), picture(0, 0b11, &[])].concat(),
            ),
            (
                "after a lone field",
                [sequence(), picture(0, 0b01, &[])].concat(),
            ),
        ] {
            // The short header takes the count after the group's highest,
            // and the cut coding extension's header its temporal_reference.
            for (case, cut, order) in [
                ("header", &cut_header, (0, 1)),
                ("coding extension", &cut_coding, (0, 1)),
            ] {
                let stream = [before.as_slice(), cut].concat();
                let (found, _) = access_units(&stream)?;
                assert_eq!(
                    found
                        .iter()
                        .map(|unit| unit.range.clone())
                        .collect::<Vec<_>>(),
                    [0..before.len(), before.len()..stream.len()],
                    "{path}, {case}"
                );
                assert_eq!(
                    found.get(1).map(|unit| unit.order),
                    Some(order),
                    "{path}, {case}"
                );
            }
        }
        Ok(())
    }

    /// group_of_pictures_header, 6.2.2.6: a zero time_code with its marker
    /// bit, closed_gop 1 and broken_link 0.
    fn group_header() -> Vec<u8> {
        let mut group = Writer::default();
        group.u(12, 0).flag(true).u(12, 0).flag(true).flag(false);
        unit(0xB8, &group)
    }

    /// The display counts of a stream's access units, and which of them
    /// have a position a stand-in leaves unknown.
    fn placements(stream: &[u8]) -> Result<(Vec<i64>, Vec<bool>), VideoError> {
        let (found, _, unknown) = split(stream)?;
        Ok((found.iter().map(|unit| unit.order.1).collect(), unknown))
    }

    /// 6.3.9's simple specification counts temporal_reference up by one per
    /// frame in display order from zero after a group of pictures header.
    /// A picture header too short for its temporal_reference never takes a
    /// value its group's known counts leave open, headed or not: a frame
    /// lost mid-group leaves a gap the syntax cannot tell from a real one,
    /// and a stand-in placed in it shifts every known frame above it one
    /// place late without a flag. The stand-in takes a count past the
    /// group's highest known count instead, and while a group holds any
    /// stand-in the zero anchor of 6.3.9 is never trusted, headed or not,
    /// because a stand-in coded before a known reference of its group
    /// cannot display past that reference, 6.1.1.11, so the marking starts
    /// from the lowest known count minus the stand-ins, which every known
    /// count sits above. Every known frame of the group is marked, and the
    /// session refuses it by name. The reviewer's case is I0 P3 X B2, where
    /// X takes 4 past 3, and I0 is marked with P3 and B2, because X, whose
    /// count is unreadable, could truly sit below I0.
    #[test]
    fn a_short_header_takes_no_value_its_group_leaves_open() -> Result<(), VideoError> {
        let short = vec![0x00, 0x00, 0x01, 0x00, 0x00];
        let i0 = [sequence(), group_header(), decodable_frame(0, 0b001)].concat();
        // Table 6-12's picture_coding_type: 001 intra, 010 predictive,
        // 011 bidirectional. Every picture carries decodable slices, so
        // a stand-in's decode reaches its own header and names its own
        // refusal, and never the refusal of a reference it replays
        // through.
        let frame = |reference: u64, coding: u64| decodable_frame(reference, coding);
        for (case, stream, stand_ins, counts, marked) in [
            (
                "I0 P3 B1 B2 X",
                [
                    i0.clone(),
                    frame(3, 0b010),
                    frame(1, 0b011),
                    frame(2, 0b011),
                    short.clone(),
                ]
                .concat(),
                vec![4usize],
                vec![0i64, 3, 1, 2, 4],
                vec![true, true, true, true, false],
            ),
            (
                "I0 P3 X B2",
                [i0.clone(), frame(3, 0b010), short.clone(), frame(2, 0b011)].concat(),
                vec![2],
                vec![0, 3, 4, 2],
                vec![true, true, false, true],
            ),
            (
                "I0 X X P3",
                [i0.clone(), short.clone(), short.clone(), frame(3, 0b010)].concat(),
                vec![1, 2],
                vec![0, 4, 5, 3],
                vec![true, false, false, true],
            ),
        ] {
            let (got, unknown) = placements(&stream)?;
            // Every frame holds exactly the count the rule gives it: the
            // known frames their own, each stand-in one past the group's
            // highest known count.
            assert_eq!(got, counts, "{case}");
            // Exactly the known frames a stand-in's place could shift are
            // marked, and no stand-in is.
            assert_eq!(unknown, marked, "{case}");
            let table = demux(&stream, VideoCodec::Mpeg2)?;
            let mut session = Mpeg2Session::open(&table, &stream)?;
            let mut out = Frame {
                width: 0,
                height: 0,
                y: Vec::new(),
                cb: Vec::new(),
                cr: Vec::new(),
            };
            // The frame at display position 0 is I0, the group's lowest
            // count, which the stand-in could truly sit below. The
            // marking refuses it by name, and never decodes it, so the
            // stand-in's refusal below is still its own: the decode of
            // the stand-in replays I0's pixels on the way and reaches
            // the stand-in's own unreadable header.
            assert_eq!(
                session.decode_to(0, &mut out).err(),
                Some(VideoError::Malformed {
                    structure: "MPEG-2 video",
                    reason: "a frame whose display position an unreadable picture header leaves unknown",
                }),
                "{case}"
            );
            for unit in stand_ins {
                let at = table
                    .samples()
                    .iter()
                    .position(|sample| sample.decode_index == unit)
                    .ok_or_else(|| malformed("a stand-in with no sample at its coded position"))?;
                // A stand-in is refused for its own unreadable header, the
                // picture header the next start code cuts mid-stream and
                // the end of the stream cuts at the true end, each named
                // by the picture layer. The pictures before it carry
                // decodable slices, so the name is the header's own and
                // never a slice read's.
                let last_coded = table.samples().len() - 1;
                let refused = if unit == last_coded {
                    VideoError::Truncated {
                        structure: "MPEG-2 video",
                    }
                } else {
                    VideoError::Malformed {
                        structure: "MPEG-2 video",
                        reason: "a picture header that a start code cuts short",
                    }
                };
                assert_eq!(
                    session.decode_to(at, &mut out).err(),
                    Some(refused),
                    "{case}: stand-in {unit}"
                );
            }
        }
        Ok(())
    }

    /// I0 P4 X B2 after a group header leaves 1 and 3 open below 4, and 5
    /// above, so X takes 5, past the group's highest count. While the
    /// group holds X the zero anchor of 6.3.9 is never trusted, because X
    /// coded before the known reference P4 cannot display past it,
    /// 6.1.1.11, so the marking starts from the lowest known count minus
    /// the stand-ins, -1, which every known count sits above, and I0 is
    /// marked with B2 and P4. With no group header the group may start
    /// below its lowest count the same way, so every known frame of
    /// I0 P3 B1 B2 X is marked.
    #[test]
    fn a_short_header_with_no_single_place_marks_the_frames_it_may_shift() -> Result<(), VideoError>
    {
        let short = vec![0x00, 0x00, 0x01, 0x00, 0x00];
        let frame = |reference: u64| picture(reference, 0b11, &[]);
        let two_gaps = [
            sequence(),
            group_header(),
            frame(0),
            frame(4),
            short.clone(),
            frame(2),
        ]
        .concat();
        assert_eq!(
            placements(&two_gaps)?,
            (vec![0, 4, 5, 2], vec![true, true, false, true])
        );
        let unheaded = [
            sequence(),
            frame(0),
            frame(3),
            frame(1),
            frame(2),
            short.clone(),
        ]
        .concat();
        assert_eq!(
            placements(&unheaded)?,
            (vec![0, 3, 1, 2, 4], vec![true, true, true, true, false])
        );
        Ok(())
    }

    /// A short header whose place is not known takes a count past every
    /// real count of its group, however long the group. At low_delay 1,
    /// where 6.3.9 lets a big picture skip counts, no place is filled, and
    /// a group of I0, X and 1100 pictures counting 1 to 1100 through the
    /// 1024 wrap gives X 1101, above all of them and shared with none.
    #[test]
    fn an_unplaced_short_header_lies_past_every_real_count() -> Result<(), VideoError> {
        let short = vec![0x00, 0x00, 0x01, 0x00, 0x00];
        let mut stream = [
            sequence_with(true),
            group_header(),
            picture(0, 0b11, &[]),
            short,
        ]
        .concat();
        for count in 1..=1100u64 {
            stream.extend(picture(count % 1024, 0b11, &[]));
        }
        let (counts, _) = placements(&stream)?;
        let stand_in = counts.get(1).copied().unwrap_or(0);
        assert_eq!(stand_in, 1101);
        assert!(
            counts
                .iter()
                .enumerate()
                .all(|(index, &count)| index == 1 || count < stand_in)
        );
        Ok(())
    }

    /// A picture header that another header follows, and a picture header
    /// and coding extension that a header follows before any slice, are
    /// each an access unit of their own, from the prefix to the next
    /// header. 6.3.1 requires the coding extension and 6.2.3.7's
    /// picture_data() at least one slice, and the picture layer names each.
    #[test]
    fn a_picture_a_header_cuts_before_its_slices_is_an_access_unit_of_its_own()
    -> Result<(), VideoError> {
        let before = [sequence(), picture(0, 0b11, &[])].concat();
        for (case, cut) in [
            ("a picture header alone", picture_header(1)),
            (
                "a picture header and coding extension",
                [picture_header(1), coding_extension(0b11)].concat(),
            ),
        ] {
            for (next, after) in [
                ("a picture", picture(2, 0b11, &[])),
                (
                    "a sequence header",
                    [sequence(), picture(0, 0b11, &[])].concat(),
                ),
            ] {
                let stream = [before.as_slice(), &cut, &after].concat();
                assert_eq!(picture_counts(&stream)?, [1, 1, 1], "{case}, {next}");
                let (found, _) = access_units(&stream)?;
                assert_eq!(
                    found.get(1).map(|unit| unit.range.clone()),
                    Some(before.len()..before.len() + cut.len()),
                    "{case}, {next}"
                );
            }
        }
        Ok(())
    }

    /// 6.2.3.7: slices belong to the picture_data() of a picture. A slice
    /// with no picture open has no temporal_reference to order it by,
    /// 6.3.9, so it refuses the stream: one before any picture, and one
    /// after a repeat sequence header that lost its picture header.
    #[test]
    fn a_slice_with_no_picture_header_before_it_refuses_the_stream() {
        let orphan = Some(VideoError::Malformed {
            structure: "MPEG-2 video",
            reason: "a slice with no picture header before it",
        });
        let first = [sequence(), slice_unit(), picture(0, 0b11, &[])].concat();
        assert_eq!(access_units(&first).err(), orphan);
        let lost = [
            sequence(),
            picture(0, 0b11, &[]),
            sequence(),
            slice_unit(),
            picture(1, 0b11, &[]),
        ]
        .concat();
        assert_eq!(access_units(&lost).err(), orphan);
    }

    /// Table 6-14 reserves picture_structure 00, so a picture carrying it
    /// is no field and awaits no second field, and as the picture after a
    /// lone field it completes nothing. A bottom field of the same
    /// temporal_reference after it, and a 00 after a top field, each split.
    #[test]
    fn a_reserved_picture_structure_awaits_no_second_field() -> Result<(), VideoError> {
        let first = [sequence(), picture(0, 0b00, &[]), picture(0, 0b10, &[])].concat();
        assert_eq!(picture_counts(&first)?, [1, 1]);
        let second = [sequence(), picture(0, 0b01, &[]), picture(0, 0b00, &[])].concat();
        assert_eq!(picture_counts(&second)?, [1, 1]);
        Ok(())
    }

    /// 5.2.3: zero bytes before a start code may be stuffing or the last
    /// coded bits of the slice before it, so an access unit keeps every
    /// byte up to the next unit's 0x000001 prefix. The first picture's slice
    /// payload ends in two zero bytes, and the access unit ends after them.
    #[test]
    fn an_access_unit_keeps_its_zero_bytes_up_to_the_next_prefix() -> Result<(), VideoError> {
        let first = [sequence(), picture(0, 0b11, &[0x00, 0x00])].concat();
        let stream = [first.as_slice(), &picture(1, 0b11, &[])].concat();
        let (found, _) = access_units(&stream)?;
        assert_eq!(
            found.first().map(|unit| unit.range.clone()),
            Some(0..first.len())
        );
        assert_eq!(
            found.get(1).map(|unit| unit.range.clone()),
            Some(first.len()..stream.len())
        );
        Ok(())
    }
}
