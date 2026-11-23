//! The private query packet parser, F-241 checkpoint C1.
//!
//! This is ONLY the allocation-free owned-input packet parser: the small
//! compilable checkpoint approved for this lease, not the complete query
//! engine. The scratch allocation owner, the native frame context checks,
//! the numeric evaluation and the readback encoding are the NEXT tasks and
//! are deliberately absent here.
//!
//! The worker flushes surviving query intents as one owned packed buffer of
//! at most two records, each an 8-byte header plus its payload, back to
//! back. The header is little-endian `[u16 kind][u16 viewport][u32
//! payload_len]` and its private kind namespace, 1 = point and 2 = region,
//! is separate from the eleven-entry global viewport command catalogue,
//! which this module neither reads nor changes.
//!
//! [`parse_query_packet`] consumes the incoming `Vec<u8>` and validates it
//! in place. The packet keeps the caller's exact allocation, never copies
//! it and never builds child coordinate buffers. A fixed pair of concrete
//! record descriptors stores only each record's byte range and the scalar
//! fields validation already read from that range, and the header and
//! coordinate accessors read the validated owned input directly, so an
//! exact `f64` coordinate is reconstructed bit for bit at read time. There
//! is no new trait, no generic framework and no `unsafe`. All length and
//! index arithmetic is overflow-safe, every read goes through a
//! panic-free bounds-checked helper, and there are no `as` casts:
//! widening goes through `try_from` with a conservative, length-tightening
//! fallback.
//!
//! Validation order inside one record is fixed. The header bounds are
//! checked first, then the private kind and viewport guards, then the
//! record's own bounds against its DECLARED payload length, and only then
//! the kind's payload shape and, last, the common request fields. A
//! complete header declaring a payload shorter than its kind requires is
//! therefore a named refusal, never an out-of-bounds read, and a region's
//! shape and count are read only after the 32-byte minimum that holds
//! them is guaranteed present.

/// The wire header's size, `[u16 kind][u16 viewport][u32 payload_len]`.
const HEADER_BYTES: usize = 8;

/// F-241 checkpoint C3. The borrowed CPU point and region engine, promoted
/// beside this parser: it compiles wherever this module compiles, so the
/// shipping video worker carries it and the native tests prove the same
/// body. The scratch owner, region evaluator and readback entry live here;
/// the Session adapter, ticket handling and wasm export are the video
/// source's and the glue's.
#[path = "query_engine.rs"]
pub(crate) mod query_engine;

/// The private query kind for a single-index point, not a global command.
const KIND_POINT: u16 = 1;

/// The private query kind for a region selection, not a global command.
const KIND_REGION: u16 = 2;

/// The private query viewport id. The global catalogue's viewport 0 and
/// its eleven command kinds are a different namespace entirely.
const QUERY_VIEWPORT: u16 = 1;

/// The record payload every kind carries: requestId, epoch, frame and
/// revision, 24 bytes, before any kind-specific fields.
const COMMON_PAYLOAD_BYTES: usize = 24;

/// A point record's payload: the common fields plus column and row u32.
const POINT_PAYLOAD_BYTES: usize = COMMON_PAYLOAD_BYTES + 8;

/// A region record's payload before its coordinate pairs: the common
/// fields plus shape and count u32. Both live here, so nothing below
/// this minimum may be read from a region.
const REGION_FIXED_PAYLOAD_BYTES: usize = COMMON_PAYLOAD_BYTES + 8;

/// One x/y f64 pair on the wire.
const PAIR_BYTES: usize = 16;

/// Shape 1, a rectangle, carrying its two corners.
const SHAPE_RECTANGLE: u32 = 1;

/// Shape 2, an ellipse, carrying its centre then its positive radii.
const SHAPE_ELLIPSE: u32 = 2;

/// Shape 3, a polygon, carrying 3 to 4,000 vertices.
const SHAPE_POLYGON: u32 = 3;

/// A rectangle always carries exactly two corners.
const RECTANGLE_PAIRS: u32 = 2;

/// An ellipse always carries exactly centre plus radii, two pairs.
const ELLIPSE_PAIRS: u32 = 2;

/// The fewest vertices a polygon may carry.
const POLYGON_MIN_PAIRS: u32 = 3;

/// The most vertices a polygon may carry.
const POLYGON_MAX_PAIRS: u32 = 4_000;

/// The most records one packet may carry, one point and one region.
const MAX_RECORDS: usize = 2;

/// The raw transport ceiling for one packet, 65,536 bytes. A fully valid
/// maximum packet is smaller: a 4,000-vertex region record is 64,040 bytes
/// and a point record is 40, so the normal maximum is 64,080.
const MAX_PACKET_BYTES: usize = 65_536;

/// The largest u64 a JavaScript Number can hold exactly, 2^53 - 1. Request
/// ids and revisions must stay inside it so the shell never sees a rounded
/// id, and they are never compared to epochs.
const SAFE_JS_INTEGER: u64 = 9_007_199_254_740_991;

/// Why [`parse_query_packet`] refused a packet. Every variant names the
/// concrete structure it found, a private parser outcome with no ABI code
/// and no Session refusal claim.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueryPacketError {
    /// The packet is above the 65,536-byte raw ceiling.
    TooLarge {
        /// The refused byte length.
        len: usize,
    },
    /// A record header or payload runs past the end of the input, or the
    /// input ends inside one.
    Truncated {
        /// The byte offset the record starts at.
        offset: usize,
        /// The bytes the record needs from its own offset.
        needed: usize,
        /// The bytes actually available from that offset.
        available: usize,
    },
    /// A record's payload length disagrees with what its kind and shape
    /// require. Payload sizes are checked EXACT, never at-least.
    MalformedLength {
        /// The record's private kind.
        kind: u16,
        /// The payload length the header declared.
        payload_len: u32,
    },
    /// A region's pair count disagrees with its shape or its payload size.
    MalformedCount {
        /// The region's shape.
        shape: u32,
        /// The pair count the payload declared.
        count: u32,
    },
    /// The kind is neither 1 (point) nor 2 (region).
    UnknownKind {
        /// The refused kind.
        kind: u16,
    },
    /// The viewport is not the private query viewport 1.
    UnknownViewport {
        /// The refused viewport id.
        viewport: u16,
    },
    /// The shape is not 1 (rectangle), 2 (ellipse) or 3 (polygon).
    UnknownShape {
        /// The refused shape.
        shape: u32,
    },
    /// A second record carries a kind already present in the packet.
    DuplicateKind {
        /// The repeated private kind.
        kind: u16,
    },
    /// Two records carry the same request id.
    DuplicateRequestId {
        /// The repeated id.
        request_id: u64,
    },
    /// The two records do not target the same epoch, frame and revision.
    TargetMismatch {
        /// The later record's epoch.
        epoch: u32,
        /// The later record's frame.
        frame: u32,
        /// The later record's revision.
        revision: u64,
    },
    /// A requestId or revision is above the safe JavaScript integer bound
    /// and would be rounded or truncated on the shell side.
    UnsafeInteger {
        /// Which field is out of range.
        field: UnsafeField,
        /// The refused value.
        value: u64,
    },
    /// A coordinate pair is NaN or infinite.
    NonFiniteCoordinate {
        /// The region's shape.
        shape: u32,
        /// The index of the refused pair within the record.
        pair: usize,
    },
    /// An ellipse radius is zero or negative. Radii must be positive.
    NonPositiveRadius,
    /// A third record where at most two are permitted.
    RecordLimit,
}

/// Which u64 field exceeded the safe JavaScript integer bound.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnsafeField {
    /// The record's requestId.
    RequestId,
    /// The record's revision.
    Revision,
}

/// One validated record's descriptor. It stores only the record's byte
/// range and the scalar fields validation read from that range, never a
/// coordinate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct RecordSlot {
    /// The record's private kind, 1 or 2.
    kind: u16,
    /// The byte offset of the record's 8-byte header.
    start: usize,
    /// The record's requestId, read from the owned input during
    /// validation.
    request_id: u64,
    /// The record's target epoch.
    epoch: u32,
    /// The record's target frame index.
    frame: u32,
    /// The record's target revision.
    revision: u64,
    /// The region's shape, 0 for a point record.
    shape: u32,
    /// The region's declared pair count, 0 for a point record.
    count: u32,
}

impl RecordSlot {
    /// The byte offset of the record's payload, just past its header.
    fn payload_start(&self) -> usize {
        self.start + HEADER_BYTES
    }
}

/// A validated query packet. It OWNS the incoming `Vec<u8>`, keeps the
/// caller's exact allocation and refers to it by range. There is no child
/// coordinate buffer anywhere in it and no clone of the owned input.
#[derive(Debug, PartialEq, Eq)]
pub struct QueryPacket {
    input: Vec<u8>,
    /// The record descriptors in wire order, at most two.
    records: [Option<RecordSlot>; MAX_RECORDS],
}

impl QueryPacket {
    /// The owned input, still the caller's exact allocation, header bytes
    /// included. The later scratch-owner task consumes it from here.
    pub fn input(&self) -> &Vec<u8> {
        &self.input
    }

    /// How many records the packet carries, 0 to 2.
    pub fn record_count(&self) -> usize {
        self.records.iter().flatten().count()
    }

    /// The record at `index` in wire order, borrowing the owned input.
    /// Descriptors and reads are concrete, there is no trait here.
    pub fn record(&self, index: usize) -> Option<QueryRecord<'_>> {
        let slot = *self.records.get(index)?.as_ref()?;
        Some(QueryRecord {
            input: &self.input,
            slot,
        })
    }
}

/// A borrowed view of one validated record. The header accessor reads the
/// packet's owned input directly and every coordinate accessor reads it
/// directly, so coordinates keep their exact f64 values and no additional
/// coordinate buffer is ever built. The common scalar fields were read
/// from that same owned input during validation and are carried by the
/// descriptor.
#[derive(Debug, Clone, Copy)]
pub struct QueryRecord<'a> {
    input: &'a [u8],
    slot: RecordSlot,
}

impl QueryRecord<'_> {
    /// The record's private kind, 1 for a point and 2 for a region.
    pub fn kind(&self) -> u16 {
        self.slot.kind
    }

    /// The header's viewport id, read directly from the validated owned
    /// input. Validation admitted only the private query viewport, so the
    /// panic-free fallback is unreachable and exists to keep the accessor
    /// itself bounds-checked.
    pub fn viewport(&self) -> u16 {
        read_u16(self.input, self.slot.start + 2).unwrap_or(0)
    }

    /// The record's requestId, read from the owned input during
    /// validation.
    pub fn request_id(&self) -> u64 {
        self.slot.request_id
    }

    /// The record's target epoch, an opaque equality identity only.
    pub fn epoch(&self) -> u32 {
        self.slot.epoch
    }

    /// The record's target frame index.
    pub fn frame(&self) -> u32 {
        self.slot.frame
    }

    /// The record's target revision, read from the owned input during
    /// validation.
    pub fn revision(&self) -> u64 {
        self.slot.revision
    }

    /// The point's column and row, read directly from the validated owned
    /// input, when this record is a point.
    pub fn point(&self) -> Option<QueryPoint> {
        if self.slot.kind != KIND_POINT {
            return None;
        }
        let base = self.slot.payload_start() + COMMON_PAYLOAD_BYTES;
        let column = read_u32(self.input, base)?;
        let row = read_u32(self.input, base.checked_add(4)?)?;
        Some(QueryPoint { column, row })
    }

    /// The region's borrowed coordinate view, when this record is a region.
    pub fn region(&self) -> Option<QueryRegion<'_>> {
        if self.slot.kind != KIND_REGION {
            return None;
        }
        Some(QueryRegion {
            input: self.input,
            base: self.slot.payload_start() + REGION_FIXED_PAYLOAD_BYTES,
            slot: self.slot,
        })
    }
}

/// A validated point's column and row. They are u32 grid indices on the
/// converted visible image grid, whose bounds remain native authority.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QueryPoint {
    /// The point's column index.
    pub column: u32,
    /// The point's row index.
    pub row: u32,
}

/// A borrowed view of one validated region's coordinate pairs, read
/// directly from the packet's owned input.
#[derive(Debug, Clone, Copy)]
pub struct QueryRegion<'a> {
    input: &'a [u8],
    /// The byte offset of the first coordinate pair.
    base: usize,
    slot: RecordSlot,
}

impl QueryRegion<'_> {
    /// The region's shape, 1 rectangle, 2 ellipse or 3 polygon, validated
    /// during parsing.
    pub fn shape(&self) -> u32 {
        self.slot.shape
    }

    /// The declared pair count, already exact-checked against the payload
    /// during parsing.
    pub fn count(&self) -> u32 {
        self.slot.count
    }

    /// The x of pair `index`, read from the owned input with its exact
    /// f64 value, or None when the index is outside the declared count.
    pub fn x(&self, index: usize) -> Option<f64> {
        let offset = self.pair_offset(index)?;
        read_f64(self.input, offset)
    }

    /// The y of pair `index`, read from the owned input with its exact
    /// f64 value, or None when the index is outside the declared count.
    pub fn y(&self, index: usize) -> Option<f64> {
        let offset = self.pair_offset(index)?;
        read_f64(self.input, offset.checked_add(8)?)
    }

    /// The byte offset of pair `index`, or None when the index is outside
    /// the declared count or the arithmetic would overflow.
    fn pair_offset(&self, index: usize) -> Option<usize> {
        if index >= byte_len(self.slot.count) {
            return None;
        }
        let stride = index.checked_mul(PAIR_BYTES)?;
        self.base.checked_add(stride)
    }
}

/// Parse one owned query packet, validating it in place.
///
/// The `Vec<u8>` is consumed and, on success, kept as the packet's exact
/// allocation. Nothing is copied and no child coordinate buffer is built.
/// On any refusal the input is dropped, because owning the refused bytes
/// is the later scratch-owner task's concern, not this parser's.
pub fn parse_query_packet(input: Vec<u8>) -> Result<QueryPacket, QueryPacketError> {
    if input.len() > MAX_PACKET_BYTES {
        return Err(QueryPacketError::TooLarge { len: input.len() });
    }
    let input_len = input.len();
    let mut packet = QueryPacket {
        input,
        records: [None, None],
    };
    let mut offset = 0usize;
    let mut target: Option<(u32, u32, u64)> = None;
    while offset < input_len {
        if packet.record_count() == MAX_RECORDS {
            return Err(QueryPacketError::RecordLimit);
        }
        let available = input_len - offset;
        if available < HEADER_BYTES {
            return Err(QueryPacketError::Truncated {
                offset,
                needed: HEADER_BYTES,
                available,
            });
        }
        let kind = match read_u16(&packet.input, offset) {
            Some(kind) => kind,
            None => {
                return Err(QueryPacketError::Truncated {
                    offset,
                    needed: HEADER_BYTES,
                    available,
                });
            }
        };
        let viewport = match read_u16(&packet.input, offset + 2) {
            Some(viewport) => viewport,
            None => {
                return Err(QueryPacketError::Truncated {
                    offset,
                    needed: HEADER_BYTES,
                    available,
                });
            }
        };
        let payload_len = match read_u32(&packet.input, offset + 4) {
            Some(payload_len) => payload_len,
            None => {
                return Err(QueryPacketError::Truncated {
                    offset,
                    needed: HEADER_BYTES,
                    available,
                });
            }
        };
        if kind != KIND_POINT && kind != KIND_REGION {
            return Err(QueryPacketError::UnknownKind { kind });
        }
        if viewport != QUERY_VIEWPORT {
            return Err(QueryPacketError::UnknownViewport { viewport });
        }
        if packet
            .records
            .iter()
            .flatten()
            .any(|slot| slot.kind == kind)
        {
            return Err(QueryPacketError::DuplicateKind { kind });
        }
        let payload = byte_len(payload_len);
        let needed = match HEADER_BYTES.checked_add(payload) {
            Some(needed) => needed,
            None => {
                return Err(QueryPacketError::Truncated {
                    offset,
                    needed: usize::MAX,
                    available,
                });
            }
        };
        if needed > available {
            return Err(QueryPacketError::Truncated {
                offset,
                needed,
                available,
            });
        }
        // The kind's OWN payload shape is validated before any common
        // field is read, so a short declared payload is a named refusal
        // and never an out-of-bounds read.
        let (shape, count) = if kind == KIND_POINT {
            if payload != POINT_PAYLOAD_BYTES {
                return Err(QueryPacketError::MalformedLength { kind, payload_len });
            }
            (0, 0)
        } else {
            validate_region_payload(&packet.input, payload_start(offset), payload_len)?
        };
        let payload_start = payload_start(offset);
        let request_id = read_u64(&packet.input, payload_start);
        let (Some(request_id), Some(epoch), Some(frame), Some(revision)) = (
            request_id,
            read_u32(&packet.input, payload_start + 8),
            read_u32(&packet.input, payload_start + 12),
            read_u64(&packet.input, payload_start + 16),
        ) else {
            return Err(QueryPacketError::Truncated {
                offset,
                needed,
                available,
            });
        };
        if request_id > SAFE_JS_INTEGER {
            return Err(QueryPacketError::UnsafeInteger {
                field: UnsafeField::RequestId,
                value: request_id,
            });
        }
        if revision > SAFE_JS_INTEGER {
            return Err(QueryPacketError::UnsafeInteger {
                field: UnsafeField::Revision,
                value: revision,
            });
        }
        let tuple = (epoch, frame, revision);
        if let Some(previous) = target {
            if previous != tuple {
                return Err(QueryPacketError::TargetMismatch {
                    epoch,
                    frame,
                    revision,
                });
            }
        } else {
            target = Some(tuple);
        }
        if packet
            .records
            .iter()
            .flatten()
            .any(|slot| slot.request_id == request_id)
        {
            return Err(QueryPacketError::DuplicateRequestId { request_id });
        }
        let slot_index = packet.record_count();
        let Some(slot) = packet.records.get_mut(slot_index) else {
            return Err(QueryPacketError::RecordLimit);
        };
        *slot = Some(RecordSlot {
            kind,
            start: offset,
            request_id,
            epoch,
            frame,
            revision,
            shape,
            count,
        });
        // The record bounds were checked above, so this stays inside the
        // input and cannot overflow.
        offset += needed;
    }
    Ok(packet)
}

/// The byte offset of a record's payload, just past its header.
fn payload_start(offset: usize) -> usize {
    offset + HEADER_BYTES
}

/// Validate one region record's payload sizes and coordinates in place.
///
/// The payload must carry at least the 32 fixed bytes that hold the
/// common fields, shape and count, the shape must be known, its count
/// must be exactly what the shape carries, the payload length must be
/// exact, every coordinate must be finite and an ellipse's radii must be
/// positive. Nothing is copied. The validated shape and count come back
/// for the record descriptor.
fn validate_region_payload(
    input: &[u8],
    payload_start: usize,
    payload_len: u32,
) -> Result<(u32, u32), QueryPacketError> {
    let payload = byte_len(payload_len);
    if payload < REGION_FIXED_PAYLOAD_BYTES {
        return Err(QueryPacketError::MalformedLength {
            kind: KIND_REGION,
            payload_len,
        });
    }
    let shape = read_u32(input, payload_start + COMMON_PAYLOAD_BYTES);
    let count = read_u32(input, payload_start + COMMON_PAYLOAD_BYTES + 4);
    let (Some(shape), Some(count)) = (shape, count) else {
        return Err(QueryPacketError::MalformedLength {
            kind: KIND_REGION,
            payload_len,
        });
    };
    let pairs = match shape {
        SHAPE_RECTANGLE => {
            if count != RECTANGLE_PAIRS {
                return Err(QueryPacketError::MalformedCount { shape, count });
            }
            RECTANGLE_PAIRS
        }
        SHAPE_ELLIPSE => {
            if count != ELLIPSE_PAIRS {
                return Err(QueryPacketError::MalformedCount { shape, count });
            }
            ELLIPSE_PAIRS
        }
        SHAPE_POLYGON => {
            if !(POLYGON_MIN_PAIRS..=POLYGON_MAX_PAIRS).contains(&count) {
                return Err(QueryPacketError::MalformedCount { shape, count });
            }
            count
        }
        _ => return Err(QueryPacketError::UnknownShape { shape }),
    };
    let expected = match byte_len(pairs)
        .checked_mul(PAIR_BYTES)
        .and_then(|bytes| REGION_FIXED_PAYLOAD_BYTES.checked_add(bytes))
    {
        Some(expected) => expected,
        None => return Err(QueryPacketError::MalformedCount { shape, count }),
    };
    if payload != expected {
        return Err(QueryPacketError::MalformedLength {
            kind: KIND_REGION,
            payload_len,
        });
    }
    let base = payload_start + REGION_FIXED_PAYLOAD_BYTES;
    for index in 0..byte_len(pairs) {
        let stride = match index.checked_mul(PAIR_BYTES) {
            Some(stride) => stride,
            None => return Err(QueryPacketError::MalformedCount { shape, count }),
        };
        let offset = match base.checked_add(stride) {
            Some(offset) => offset,
            None => return Err(QueryPacketError::MalformedCount { shape, count }),
        };
        let y_offset = match offset.checked_add(8) {
            Some(y_offset) => y_offset,
            None => {
                return Err(QueryPacketError::MalformedLength {
                    kind: KIND_REGION,
                    payload_len,
                });
            }
        };
        let (Some(x), Some(y)) = (read_f64(input, offset), read_f64(input, y_offset)) else {
            return Err(QueryPacketError::MalformedLength {
                kind: KIND_REGION,
                payload_len,
            });
        };
        if !x.is_finite() || !y.is_finite() {
            return Err(QueryPacketError::NonFiniteCoordinate { shape, pair: index });
        }
    }
    if shape == SHAPE_ELLIPSE {
        let radii = base + PAIR_BYTES;
        let (Some(radius_x), Some(radius_y)) = (read_f64(input, radii), read_f64(input, radii + 8))
        else {
            return Err(QueryPacketError::MalformedLength {
                kind: KIND_REGION,
                payload_len,
            });
        };
        if radius_x <= 0.0 || radius_y <= 0.0 {
            return Err(QueryPacketError::NonPositiveRadius);
        }
    }
    Ok((shape, count))
}

/// Widen a u32 byte length to usize without an `as` cast. usize is at
/// least 32 bits on every supported target, so the fallback is
/// unreachable, and it only ever tightens a length check rather than
/// loosening one.
fn byte_len(value: u32) -> usize {
    usize::try_from(value).unwrap_or(usize::MAX)
}

/// Read a little-endian u16, bounds-checked and panic-free.
fn read_u16(input: &[u8], offset: usize) -> Option<u16> {
    let end = offset.checked_add(2)?;
    let bytes = input.get(offset..end)?;
    let first = *bytes.first()?;
    let second = *bytes.get(1)?;
    Some(u16::from_le_bytes([first, second]))
}

/// Read a little-endian u32, bounds-checked and panic-free.
fn read_u32(input: &[u8], offset: usize) -> Option<u32> {
    let end = offset.checked_add(4)?;
    let bytes = input.get(offset..end)?;
    let mut array = [0u8; 4];
    array.copy_from_slice(bytes);
    Some(u32::from_le_bytes(array))
}

/// Read a little-endian u64, bounds-checked and panic-free.
fn read_u64(input: &[u8], offset: usize) -> Option<u64> {
    let end = offset.checked_add(8)?;
    let bytes = input.get(offset..end)?;
    let mut array = [0u8; 8];
    array.copy_from_slice(bytes);
    Some(u64::from_le_bytes(array))
}

/// Read a little-endian f64 from validated bounds, exact bits preserved.
fn read_f64(input: &[u8], offset: usize) -> Option<f64> {
    let end = offset.checked_add(8)?;
    let bytes = input.get(offset..end)?;
    let mut array = [0u8; 8];
    array.copy_from_slice(bytes);
    Some(f64::from_le_bytes(array))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The largest u64 a JavaScript Number holds exactly.
    const SAFE_MAX: u64 = 9_007_199_254_740_991;

    /// One u64 above the safe JavaScript integer bound.
    const UNSAFE: u64 = 9_007_199_254_740_992;

    /// The shared target tuple the pair tests use.
    const EPOCH: u32 = 3;
    const FRAME: u32 = 977;
    const REVISION: u64 = 1 << 40;

    /// Guarded narrowing of a test length to the wire's u32.
    fn u32_of(value: usize) -> u32 {
        assert!(u32::try_from(value).is_ok(), "a test length fits u32");
        u32::try_from(value).unwrap_or(u32::MAX)
    }

    /// A record header, kind then viewport then payload length.
    fn header(kind: u16, payload_len: usize) -> Vec<u8> {
        header_viewport(kind, QUERY_VIEWPORT, payload_len)
    }

    /// A record header with an explicit viewport id.
    fn header_viewport(kind: u16, viewport: u16, payload_len: usize) -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&kind.to_le_bytes());
        bytes.extend_from_slice(&viewport.to_le_bytes());
        bytes.extend_from_slice(&u32_of(payload_len).to_le_bytes());
        bytes
    }

    /// The common 24 payload bytes, requestId then epoch then frame then
    /// revision, all little-endian.
    fn common(request_id: u64, epoch: u32, frame: u32, revision: u64) -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&request_id.to_le_bytes());
        bytes.extend_from_slice(&epoch.to_le_bytes());
        bytes.extend_from_slice(&frame.to_le_bytes());
        bytes.extend_from_slice(&revision.to_le_bytes());
        bytes
    }

    /// A complete point record, 40 bytes.
    fn point_record(
        request_id: u64,
        epoch: u32,
        frame: u32,
        revision: u64,
        column: u32,
        row: u32,
    ) -> Vec<u8> {
        let mut bytes = header(KIND_POINT, POINT_PAYLOAD_BYTES);
        bytes.extend(common(request_id, epoch, frame, revision));
        bytes.extend_from_slice(&column.to_le_bytes());
        bytes.extend_from_slice(&row.to_le_bytes());
        bytes
    }

    /// A complete region record, its header plus shape, count and pairs.
    fn region_record(
        request_id: u64,
        epoch: u32,
        frame: u32,
        revision: u64,
        shape: u32,
        pairs: &[(f64, f64)],
    ) -> Vec<u8> {
        let mut bytes = header(
            KIND_REGION,
            REGION_FIXED_PAYLOAD_BYTES + pairs.len() * PAIR_BYTES,
        );
        bytes.extend(common(request_id, epoch, frame, revision));
        bytes.extend_from_slice(&shape.to_le_bytes());
        bytes.extend_from_slice(&u32_of(pairs.len()).to_le_bytes());
        for (x, y) in pairs {
            bytes.extend_from_slice(&x.to_le_bytes());
            bytes.extend_from_slice(&y.to_le_bytes());
        }
        bytes
    }

    /// Borrow the packet's only record, asserting it exists first so the
    /// setup is never vacuous.
    fn sole_record(packet: &QueryPacket) -> Option<QueryRecord<'_>> {
        assert_eq!(packet.record_count(), 1, "the packet holds one record");
        packet.record(0)
    }

    #[test]
    fn the_minimal_point_packet_keeps_the_callers_exact_allocation() -> Result<(), QueryPacketError>
    {
        let raw = point_record(7, EPOCH, FRAME, REVISION, 1, 0);
        let ptr = raw.as_ptr();
        let capacity = raw.capacity();
        let packet = parse_query_packet(raw)?;
        assert_eq!(
            packet.input().as_ptr(),
            ptr,
            "the caller's input allocation was copied"
        );
        assert_eq!(
            packet.input().capacity(),
            capacity,
            "the input allocation grew or shrank"
        );
        let Some(record) = sole_record(&packet) else {
            return Ok(());
        };
        assert_eq!(record.kind(), KIND_POINT);
        assert_eq!(record.viewport(), QUERY_VIEWPORT);
        assert_eq!(record.request_id(), 7);
        assert_eq!(record.epoch(), EPOCH);
        assert_eq!(record.frame(), FRAME);
        assert_eq!(record.revision(), REVISION);
        assert_eq!(record.point(), Some(QueryPoint { column: 1, row: 0 }));
        assert!(record.region().is_none(), "a point is not a region");
        Ok(())
    }

    #[test]
    fn an_empty_packet_carries_zero_records() -> Result<(), QueryPacketError> {
        let packet = parse_query_packet(Vec::new())?;
        assert_eq!(packet.record_count(), 0);
        assert!(packet.record(0).is_none(), "there is no first record");
        Ok(())
    }

    #[test]
    fn ellipse_coordinates_keep_their_exact_f64_values() -> Result<(), QueryPacketError> {
        let raw = region_record(
            11,
            EPOCH,
            FRAME,
            REVISION,
            SHAPE_ELLIPSE,
            &[(0.1, 2.5), (3.5, 4.5)],
        );
        let packet = parse_query_packet(raw)?;
        let Some(record) = sole_record(&packet) else {
            return Ok(());
        };
        let region_view = record.region();
        assert!(
            region_view.is_some(),
            "an ellipse record carries a region view"
        );
        let Some(region) = region_view else {
            return Ok(());
        };
        assert_eq!(region.shape(), SHAPE_ELLIPSE);
        assert_eq!(region.count(), 2);
        assert_eq!(region.x(0), Some(0.1), "0.1 is not representable in f32");
        assert_eq!(region.y(0), Some(2.5));
        assert_eq!(region.x(1), Some(3.5));
        assert_eq!(region.y(1), Some(4.5));
        assert_eq!(region.x(2), None, "the count bounds the reads");
        assert_eq!(region.y(2), None);
        assert!(record.point().is_none(), "a region is not a point");
        Ok(())
    }

    #[test]
    fn a_rectangle_carries_exactly_two_corners() -> Result<(), QueryPacketError> {
        let raw = region_record(
            12,
            EPOCH,
            FRAME,
            REVISION,
            SHAPE_RECTANGLE,
            &[(-0.5, -0.5), (1.5, 0.5)],
        );
        let packet = parse_query_packet(raw)?;
        let Some(record) = sole_record(&packet) else {
            return Ok(());
        };
        let region_view = record.region();
        assert!(
            region_view.is_some(),
            "a rectangle record carries a region view"
        );
        let Some(region) = region_view else {
            return Ok(());
        };
        assert_eq!(region.shape(), SHAPE_RECTANGLE);
        assert_eq!(region.count(), 2);
        assert_eq!(region.x(1), Some(1.5));
        assert_eq!(region.y(1), Some(0.5));
        Ok(())
    }

    #[test]
    fn a_three_vertex_polygon_is_valid() -> Result<(), QueryPacketError> {
        let raw = region_record(
            13,
            EPOCH,
            FRAME,
            REVISION,
            SHAPE_POLYGON,
            &[(-0.5, -0.5), (1.5, -0.5), (0.5, 0.5)],
        );
        let packet = parse_query_packet(raw)?;
        let Some(record) = sole_record(&packet) else {
            return Ok(());
        };
        let region_view = record.region();
        assert!(
            region_view.is_some(),
            "a polygon record carries a region view"
        );
        let Some(region) = region_view else {
            return Ok(());
        };
        assert_eq!(region.shape(), SHAPE_POLYGON);
        assert_eq!(region.count(), 3);
        assert_eq!(region.x(2), Some(0.5));
        assert_eq!(region.y(2), Some(0.5));
        Ok(())
    }

    #[test]
    fn the_polygon_vertex_cap_of_4000_is_admitted() -> Result<(), QueryPacketError> {
        let pairs: Vec<(f64, f64)> = (0..POLYGON_MAX_PAIRS)
            .map(|i| (f64::from(i) * 0.5, f64::from(i) * -0.25))
            .collect();
        let raw = region_record(14, EPOCH, FRAME, REVISION, SHAPE_POLYGON, &pairs);
        assert_eq!(raw.len(), 64_040, "a capped region record is 64,040 bytes");
        let packet = parse_query_packet(raw)?;
        let Some(record) = sole_record(&packet) else {
            return Ok(());
        };
        let region_view = record.region();
        assert!(
            region_view.is_some(),
            "a polygon record carries a region view"
        );
        let Some(region) = region_view else {
            return Ok(());
        };
        assert_eq!(region.count(), POLYGON_MAX_PAIRS);
        assert_eq!(region.x(3_999), Some(1_999.5));
        assert_eq!(region.y(3_999), Some(-999.75));
        Ok(())
    }

    #[test]
    fn the_normal_maximum_packet_is_one_capped_region_and_one_point() -> Result<(), QueryPacketError>
    {
        let pairs: Vec<(f64, f64)> = (0..POLYGON_MAX_PAIRS)
            .map(|i| (f64::from(i), f64::from(i)))
            .collect();
        let mut raw = region_record(15, EPOCH, FRAME, REVISION, SHAPE_POLYGON, &pairs);
        raw.extend(point_record(16, EPOCH, FRAME, REVISION, 3, 4));
        assert_eq!(raw.len(), 64_080, "the normal maximum is 64,080 bytes");
        let packet = parse_query_packet(raw)?;
        assert_eq!(packet.record_count(), 2);
        let first = packet.record(0);
        assert!(first.is_some(), "the region record is first");
        let second = packet.record(1);
        assert!(second.is_some(), "the point record is second");
        let Some(first) = first else {
            return Ok(());
        };
        let Some(second) = second else {
            return Ok(());
        };
        assert_eq!(first.kind(), KIND_REGION);
        assert_eq!(second.kind(), KIND_POINT);
        assert_eq!(second.request_id(), 16);
        Ok(())
    }

    #[test]
    fn safe_ids_and_revisions_above_u32_are_kept_exactly() -> Result<(), QueryPacketError> {
        let raw = point_record(SAFE_MAX, EPOCH, FRAME, SAFE_MAX, 0, 0);
        let packet = parse_query_packet(raw)?;
        let Some(record) = sole_record(&packet) else {
            return Ok(());
        };
        assert_eq!(record.request_id(), SAFE_MAX);
        assert_eq!(record.revision(), SAFE_MAX);
        Ok(())
    }

    #[test]
    fn a_request_id_above_the_safe_bound_is_refused() {
        let raw = point_record(UNSAFE, EPOCH, FRAME, REVISION, 0, 0);
        assert_eq!(
            parse_query_packet(raw),
            Err(QueryPacketError::UnsafeInteger {
                field: UnsafeField::RequestId,
                value: UNSAFE
            })
        );
    }

    #[test]
    fn a_revision_above_the_safe_bound_is_refused() {
        let raw = point_record(17, EPOCH, FRAME, UNSAFE, 0, 0);
        assert_eq!(
            parse_query_packet(raw),
            Err(QueryPacketError::UnsafeInteger {
                field: UnsafeField::Revision,
                value: UNSAFE
            })
        );
    }

    #[test]
    fn a_packet_above_the_raw_ceiling_is_refused() {
        let raw = vec![0u8; MAX_PACKET_BYTES + 1];
        assert_eq!(
            parse_query_packet(raw),
            Err(QueryPacketError::TooLarge {
                len: MAX_PACKET_BYTES + 1
            })
        );
    }

    #[test]
    fn an_input_ending_inside_a_header_is_truncated() {
        let raw = vec![0u8; HEADER_BYTES - 1];
        assert_eq!(
            parse_query_packet(raw),
            Err(QueryPacketError::Truncated {
                offset: 0,
                needed: HEADER_BYTES,
                available: HEADER_BYTES - 1
            })
        );
    }

    #[test]
    fn a_header_alone_refuses_its_zero_kind() {
        let raw = vec![0u8; HEADER_BYTES];
        assert_eq!(
            parse_query_packet(raw),
            Err(QueryPacketError::UnknownKind { kind: 0 })
        );
    }

    #[test]
    fn a_header_only_point_declaring_its_full_payload_is_truncated_without_panic() {
        // A complete 8-byte header declaring 32 payload bytes, with no
        // payload behind it. The common-field reads must never run.
        let raw = header(KIND_POINT, POINT_PAYLOAD_BYTES);
        assert_eq!(raw.len(), HEADER_BYTES);
        assert_eq!(
            parse_query_packet(raw),
            Err(QueryPacketError::Truncated {
                offset: 0,
                needed: HEADER_BYTES + POINT_PAYLOAD_BYTES,
                available: HEADER_BYTES
            })
        );
    }

    #[test]
    fn a_header_only_region_declaring_its_minimum_payload_is_truncated_without_panic() {
        let raw = header(KIND_REGION, REGION_FIXED_PAYLOAD_BYTES);
        assert_eq!(raw.len(), HEADER_BYTES);
        assert_eq!(
            parse_query_packet(raw),
            Err(QueryPacketError::Truncated {
                offset: 0,
                needed: HEADER_BYTES + REGION_FIXED_PAYLOAD_BYTES,
                available: HEADER_BYTES
            })
        );
    }

    #[test]
    fn a_physically_short_point_payload_is_truncated_without_panic() {
        // Header plus only 12 of the declared 32 payload bytes.
        let mut raw = header(KIND_POINT, POINT_PAYLOAD_BYTES);
        raw.extend(common(18, EPOCH, FRAME, REVISION));
        raw.truncate(HEADER_BYTES + 12);
        assert_eq!(
            parse_query_packet(raw),
            Err(QueryPacketError::Truncated {
                offset: 0,
                needed: HEADER_BYTES + POINT_PAYLOAD_BYTES,
                available: HEADER_BYTES + 12
            })
        );
    }

    #[test]
    fn a_physically_short_region_payload_is_truncated_without_panic() {
        let mut raw = header(KIND_REGION, REGION_FIXED_PAYLOAD_BYTES);
        raw.extend(common(18, EPOCH, FRAME, REVISION));
        raw.truncate(HEADER_BYTES + COMMON_PAYLOAD_BYTES);
        assert_eq!(
            parse_query_packet(raw),
            Err(QueryPacketError::Truncated {
                offset: 0,
                needed: HEADER_BYTES + REGION_FIXED_PAYLOAD_BYTES,
                available: HEADER_BYTES + COMMON_PAYLOAD_BYTES
            })
        );
    }

    #[test]
    fn a_point_payload_that_is_not_exactly_32_bytes_is_refused() {
        let mut raw = header(KIND_POINT, COMMON_PAYLOAD_BYTES);
        raw.extend(common(19, EPOCH, FRAME, REVISION));
        assert_eq!(
            parse_query_packet(raw),
            Err(QueryPacketError::MalformedLength {
                kind: KIND_POINT,
                payload_len: u32_of(COMMON_PAYLOAD_BYTES)
            })
        );
        let mut long = header(KIND_POINT, POINT_PAYLOAD_BYTES + 8);
        long.extend(common(19, EPOCH, FRAME, REVISION));
        long.extend_from_slice(&[0u8; 16]);
        assert_eq!(
            parse_query_packet(long),
            Err(QueryPacketError::MalformedLength {
                kind: KIND_POINT,
                payload_len: u32_of(POINT_PAYLOAD_BYTES + 8)
            })
        );
    }

    #[test]
    fn trailing_bytes_after_a_valid_record_are_refused() {
        let mut raw = point_record(20, EPOCH, FRAME, REVISION, 0, 0);
        raw.push(0);
        assert_eq!(
            parse_query_packet(raw),
            Err(QueryPacketError::Truncated {
                offset: HEADER_BYTES + POINT_PAYLOAD_BYTES,
                needed: HEADER_BYTES,
                available: 1
            })
        );
    }

    #[test]
    fn an_unknown_private_kind_is_refused() {
        let mut raw = header(3, COMMON_PAYLOAD_BYTES);
        raw.extend(common(21, EPOCH, FRAME, REVISION));
        assert_eq!(
            parse_query_packet(raw),
            Err(QueryPacketError::UnknownKind { kind: 3 })
        );
    }

    #[test]
    fn a_viewport_outside_the_private_query_namespace_is_refused() {
        let mut raw = header_viewport(KIND_POINT, 2, POINT_PAYLOAD_BYTES);
        raw.extend(common(22, EPOCH, FRAME, REVISION));
        raw.extend_from_slice(&[0u8; 8]);
        assert_eq!(
            parse_query_packet(raw),
            Err(QueryPacketError::UnknownViewport { viewport: 2 })
        );
    }

    #[test]
    fn an_unknown_shape_is_refused() {
        let raw = region_record(23, EPOCH, FRAME, REVISION, 4, &[(0.0, 0.0), (1.0, 1.0)]);
        assert_eq!(
            parse_query_packet(raw),
            Err(QueryPacketError::UnknownShape { shape: 4 })
        );
    }

    #[test]
    fn a_count_outside_its_shape_is_refused() {
        let raw = region_record(
            24,
            EPOCH,
            FRAME,
            REVISION,
            SHAPE_RECTANGLE,
            &[(-0.5, -0.5), (0.5, 0.0), (1.5, 0.5)],
        );
        assert_eq!(
            parse_query_packet(raw),
            Err(QueryPacketError::MalformedCount {
                shape: SHAPE_RECTANGLE,
                count: 3
            })
        );
        let pairs: Vec<(f64, f64)> = (0..POLYGON_MAX_PAIRS + 1)
            .map(|i| (f64::from(i), f64::from(i)))
            .collect();
        let long = region_record(25, EPOCH, FRAME, REVISION, SHAPE_POLYGON, &pairs);
        assert_eq!(
            parse_query_packet(long),
            Err(QueryPacketError::MalformedCount {
                shape: SHAPE_POLYGON,
                count: POLYGON_MAX_PAIRS + 1
            })
        );
        let short = region_record(
            26,
            EPOCH,
            FRAME,
            REVISION,
            SHAPE_POLYGON,
            &[(-0.5, -0.5), (1.5, -0.5)],
        );
        assert_eq!(
            parse_query_packet(short),
            Err(QueryPacketError::MalformedCount {
                shape: SHAPE_POLYGON,
                count: 2
            })
        );
    }

    #[test]
    fn a_declared_count_the_payload_cannot_hold_is_refused_without_overflow() {
        let mut raw = header(KIND_REGION, REGION_FIXED_PAYLOAD_BYTES);
        raw.extend(common(27, EPOCH, FRAME, REVISION));
        raw.extend_from_slice(&SHAPE_POLYGON.to_le_bytes());
        raw.extend_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(
            parse_query_packet(raw),
            Err(QueryPacketError::MalformedCount {
                shape: SHAPE_POLYGON,
                count: u32::MAX
            })
        );
    }

    #[test]
    fn a_region_payload_length_that_disagrees_with_its_count_is_refused() {
        let declared = REGION_FIXED_PAYLOAD_BYTES + 3 * PAIR_BYTES;
        let mut raw = header(KIND_REGION, declared);
        raw.extend(common(28, EPOCH, FRAME, REVISION));
        raw.extend_from_slice(&SHAPE_POLYGON.to_le_bytes());
        raw.extend_from_slice(&5u32.to_le_bytes());
        raw.extend_from_slice(&[0u8; 3 * PAIR_BYTES]);
        assert_eq!(
            parse_query_packet(raw),
            Err(QueryPacketError::MalformedLength {
                kind: KIND_REGION,
                payload_len: u32_of(declared)
            })
        );
    }

    #[test]
    fn a_nan_coordinate_is_refused_with_its_pair_index() {
        let raw = region_record(
            29,
            EPOCH,
            FRAME,
            REVISION,
            SHAPE_RECTANGLE,
            &[(0.0, 0.0), (f64::NAN, 1.0)],
        );
        assert_eq!(
            parse_query_packet(raw),
            Err(QueryPacketError::NonFiniteCoordinate {
                shape: SHAPE_RECTANGLE,
                pair: 1
            })
        );
    }

    #[test]
    fn an_infinite_coordinate_is_refused() {
        let raw = region_record(
            30,
            EPOCH,
            FRAME,
            REVISION,
            SHAPE_POLYGON,
            &[(0.0, 0.0), (1.0, 1.0), (f64::INFINITY, 2.0)],
        );
        assert_eq!(
            parse_query_packet(raw),
            Err(QueryPacketError::NonFiniteCoordinate {
                shape: SHAPE_POLYGON,
                pair: 2
            })
        );
    }

    #[test]
    fn a_zero_or_negative_ellipse_radius_is_refused() {
        let zero = region_record(
            31,
            EPOCH,
            FRAME,
            REVISION,
            SHAPE_ELLIPSE,
            &[(1.0, 2.0), (0.0, 4.5)],
        );
        assert_eq!(
            parse_query_packet(zero),
            Err(QueryPacketError::NonPositiveRadius)
        );
        let negative = region_record(
            32,
            EPOCH,
            FRAME,
            REVISION,
            SHAPE_ELLIPSE,
            &[(1.0, 2.0), (3.5, -4.5)],
        );
        assert_eq!(
            parse_query_packet(negative),
            Err(QueryPacketError::NonPositiveRadius)
        );
    }

    #[test]
    fn a_point_and_region_pair_is_kept_in_wire_order_either_way() -> Result<(), QueryPacketError> {
        let point = point_record(33, EPOCH, FRAME, REVISION, 5, 6);
        let ellipse = region_record(
            34,
            EPOCH,
            FRAME,
            REVISION,
            SHAPE_ELLIPSE,
            &[(1.0, 2.0), (3.0, 4.0)],
        );
        let mut point_first = point.clone();
        point_first.extend(&ellipse);
        let packet = parse_query_packet(point_first)?;
        assert_eq!(packet.record_count(), 2);
        let first = packet.record(0);
        let second = packet.record(1);
        assert!(first.is_some() && second.is_some(), "both records parse");
        let Some(first) = first else {
            return Ok(());
        };
        let Some(second) = second else {
            return Ok(());
        };
        assert_eq!(first.kind(), KIND_POINT);
        assert_eq!(first.request_id(), 33);
        assert_eq!(second.kind(), KIND_REGION);
        assert_eq!(second.request_id(), 34);
        let mut region_first = ellipse.clone();
        region_first.extend(&point);
        let packet = parse_query_packet(region_first)?;
        let first = packet.record(0);
        let second = packet.record(1);
        assert!(first.is_some() && second.is_some(), "both records parse");
        let Some(first) = first else {
            return Ok(());
        };
        let Some(second) = second else {
            return Ok(());
        };
        assert_eq!(first.kind(), KIND_REGION);
        assert_eq!(second.kind(), KIND_POINT);
        assert_eq!(second.point(), Some(QueryPoint { column: 5, row: 6 }));
        Ok(())
    }

    #[test]
    fn a_target_tuple_mismatch_is_refused() {
        let mut frame_shift = point_record(35, EPOCH, FRAME, REVISION, 0, 0);
        frame_shift.extend(region_record(
            36,
            EPOCH,
            FRAME + 1,
            REVISION,
            SHAPE_RECTANGLE,
            &[(0.0, 0.0), (1.0, 1.0)],
        ));
        assert_eq!(
            parse_query_packet(frame_shift),
            Err(QueryPacketError::TargetMismatch {
                epoch: EPOCH,
                frame: FRAME + 1,
                revision: REVISION
            })
        );
        let mut revision_shift = point_record(37, EPOCH, FRAME, REVISION, 0, 0);
        revision_shift.extend(region_record(
            38,
            EPOCH,
            FRAME,
            REVISION + 1,
            SHAPE_ELLIPSE,
            &[(1.0, 2.0), (3.0, 4.0)],
        ));
        assert_eq!(
            parse_query_packet(revision_shift),
            Err(QueryPacketError::TargetMismatch {
                epoch: EPOCH,
                frame: FRAME,
                revision: REVISION + 1
            })
        );
    }

    #[test]
    fn a_duplicate_private_kind_is_refused() {
        let mut raw = point_record(39, EPOCH, FRAME, REVISION, 0, 0);
        raw.extend(point_record(40, EPOCH, FRAME, REVISION, 1, 1));
        assert_eq!(
            parse_query_packet(raw),
            Err(QueryPacketError::DuplicateKind { kind: KIND_POINT })
        );
    }

    #[test]
    fn a_duplicate_request_id_is_refused() {
        let mut raw = point_record(41, EPOCH, FRAME, REVISION, 0, 0);
        raw.extend(region_record(
            41,
            EPOCH,
            FRAME,
            REVISION,
            SHAPE_ELLIPSE,
            &[(1.0, 2.0), (3.0, 4.0)],
        ));
        assert_eq!(
            parse_query_packet(raw),
            Err(QueryPacketError::DuplicateRequestId { request_id: 41 })
        );
    }

    #[test]
    fn a_third_record_is_refused_by_the_record_limit() {
        let mut raw = point_record(42, EPOCH, FRAME, REVISION, 0, 0);
        raw.extend(region_record(
            43,
            EPOCH,
            FRAME,
            REVISION,
            SHAPE_ELLIPSE,
            &[(1.0, 2.0), (3.0, 4.0)],
        ));
        raw.extend(point_record(44, EPOCH, FRAME, REVISION, 1, 1));
        assert_eq!(parse_query_packet(raw), Err(QueryPacketError::RecordLimit));
    }
}
