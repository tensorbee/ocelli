/**
 * The private video query codec, F-241 checkpoint C5a.
 *
 * This module is the pure TypeScript half of the converted-video query
 * route, shared by the later main-thread facade and the later worker
 * without either importing the other. It owns four things and nothing
 * else:
 *
 * 1. Strict snapshot and normalization of the public query inputs: one
 *    u32 point coordinate pair and exactly shaped finite-f64 rectangle,
 *    ellipse and polygon regions. Every caller scalar and vertex is read
 *    exactly once, so a getter that answers differently each time cannot
 *    build a mixed request and a later caller mutation cannot change an
 *    already normalized one.
 * 2. Packing the normalized requests into one owned little-endian
 *    ArrayBuffer in the private query namespace the accepted native
 *    parser in `crates/ocelli-wasm/src/video/query.rs` already validates:
 *    kind 1 is a point, kind 2 is a region, the viewport is the private
 *    query viewport 1, the header is 8 bytes and the common correlation
 *    payload is 24 bytes.
 * 3. Decoding the native readback envelope with an exact length walk
 *    against the expected scalar correlations, refusing every malformed
 *    shape locally with a static code 0 instead of adopting any value.
 * 4. A packet header inspection for the worker side that reads only the
 *    envelope structure and each record's scalar correlation fields and
 *    never recreates a polygon coordinate object graph. Full geometry
 *    and content validation stays native.
 *
 * The existing geometry authority is the native provider set. This module
 * invents no bounds, no self-intersection rule, no area formula and no
 * half-pixel shift. A point coordinate up to 4,294,967,295 is a valid
 * local shape here, because the actual image-grid bounds remain native
 * authority. Region coordinates are finite f64 index points, fractional
 * and outside-grid included.
 *
 * Normalization and decode failures are typed locally with a static code
 * 0 so a caller can catch them without importing the main `VideoError`
 * and without any playback error path firing. Every error sentence is
 * static, never a dump of input bytes or values.
 */

import { VIDEO_ERROR_CODES } from "./video-protocol.js";

/**
 * Why a public query input or a readback envelope was refused locally.
 *
 * The static code is 0, the route's own not-a-native-refusal number: a
 * locally refused shape never names a native catalogue code and never
 * triggers a playback error callback. The class is deliberately not the
 * main `VideoError`, so a caller can catch normalization failures on
 * their own without importing the facade.
 */
export class VideoQueryInputError extends Error {
  /** The static local code, always 0. */
  static readonly CODE = 0;

  /** The static local code, always 0. */
  readonly code = VideoQueryInputError.CODE;

  constructor(message: string) {
    super(message);
    this.name = "VideoQueryInputError";
  }
}

/**
 * Why a readback envelope or a packet inspection was refused locally.
 *
 * The same static code 0 discipline as [`VideoQueryInputError`]: a
 * malformed transport is refused locally and mapped to code 0 by the
 * caller's own bridge, never to a native refusal code and never into a
 * playback error.
 */
export class VideoQueryReadbackError extends Error {
  /** The static local code, always 0. */
  static readonly CODE = 0;

  /** The static local code, always 0. */
  readonly code = VideoQueryReadbackError.CODE;

  constructor(message: string) {
    super(message);
    this.name = "VideoQueryReadbackError";
  }
}

/** The private query kind for a single-index point record. */
export const VIDEO_QUERY_KIND_POINT = 1;

/** The private query kind for a region selection record. */
export const VIDEO_QUERY_KIND_REGION = 2;

/** The private query viewport id, separate from the global catalogue. */
export const VIDEO_QUERY_VIEWPORT = 1;

/** The wire header's size, `[u16 kind][u16 viewport][u32 payload_len]`. */
export const VIDEO_QUERY_HEADER_BYTES = 8;

/** The record payload every kind carries: requestId, epoch, frame, revision. */
export const VIDEO_QUERY_COMMON_PAYLOAD_BYTES = 24;

/** A point record's payload: the common fields plus column and row u32. */
export const VIDEO_QUERY_POINT_PAYLOAD_BYTES = 32;

/** A region record's payload before its pairs: the common fields plus shape and count. */
export const VIDEO_QUERY_REGION_FIXED_PAYLOAD_BYTES = 32;

/** One x/y f64 pair on the wire. */
export const VIDEO_QUERY_PAIR_BYTES = 16;

/** A complete point record, header plus payload. */
export const VIDEO_QUERY_POINT_RECORD_BYTES =
  VIDEO_QUERY_HEADER_BYTES + VIDEO_QUERY_POINT_PAYLOAD_BYTES;

/** The raw transport ceiling for one packet. */
export const VIDEO_QUERY_MAX_PACKET_BYTES = 65536;

/** The largest valid normal packet: a 4,000-vertex region record plus a point record. */
export const VIDEO_QUERY_MAX_NORMAL_PACKET_BYTES = 64080;

/** The fewest vertices a polygon may carry. */
export const VIDEO_QUERY_POLYGON_MIN_PAIRS = 3;

/** The most vertices a polygon may carry. */
export const VIDEO_QUERY_POLYGON_MAX_PAIRS = 4000;

/** The largest value a u32 wire field carries. */
export const VIDEO_QUERY_MAX_U32 = 4294967295;

/** The largest u64 a JavaScript Number holds exactly. */
export const VIDEO_QUERY_MAX_SAFE_INTEGER = Number.MAX_SAFE_INTEGER;

/** Shape 1, a rectangle carrying its two corners. */
export const VIDEO_QUERY_SHAPE_RECTANGLE = 1;

/** Shape 2, an ellipse carrying its centre then its positive radii. */
export const VIDEO_QUERY_SHAPE_ELLIPSE = 2;

/** Shape 3, a polygon carrying 3 to 4,000 vertices. */
export const VIDEO_QUERY_SHAPE_POLYGON = 3;

/** The readback envelope's version. */
export const VIDEO_QUERY_READBACK_VERSION = 1;

/** The readback prefix: version, global code and record count. */
export const VIDEO_QUERY_READBACK_PREFIX_BYTES = 12;

/** The largest readback envelope: the prefix plus a point row and a region row. */
export const VIDEO_QUERY_READBACK_MAX_BYTES = 224;

/** A readback row's common body: the echoed header plus requestId, ok, code, epoch, frame, revision. */
export const VIDEO_QUERY_ROW_COMMON_BYTES = 40;

/** A successful point row, header plus payload. */
export const VIDEO_QUERY_POINT_ROW_BYTES = 60;

/** A successful point row's payloadLength on the wire, excluding the header. */
export const VIDEO_QUERY_POINT_ROW_PAYLOAD = 52;

/** A successful region row, header plus payload. */
export const VIDEO_QUERY_REGION_ROW_BYTES = 152;

/** A successful region row's payloadLength on the wire, excluding the header. */
export const VIDEO_QUERY_REGION_ROW_PAYLOAD = 144;

/** A refusal row, header plus its 32-byte common payload. */
export const VIDEO_QUERY_REFUSAL_ROW_BYTES = 40;

/** A refusal row's payloadLength on the wire, excluding the header. */
export const VIDEO_QUERY_REFUSAL_ROW_PAYLOAD = 32;

/**
 * The minimum payload an OUTPUT readback row carries before its common
 * fields may be read: requestId u64, ok u32, code u32, epoch u32, frame
 * u32 and revision u64, 32 bytes. The INPUT packet's common payload is
 * the different 24-byte layout, and the two are never exchanged.
 */
export const VIDEO_QUERY_ROW_COMMON_PAYLOAD_BYTES = 32;

/**
 * The correlation identity every query record carries and every readback
 * row echoes. The request id and revision are safe integers, encoded
 * through checked BigInt u64 conversion and never truncated to u32. The
 * epoch and frame are u32. The epoch is an opaque equality identity and
 * is never compared by ordering.
 */
export interface VideoQueryTarget {
  /** The caller's request id, a safe nonnegative integer. */
  readonly requestId: number;
  /** The captured source epoch, u32. */
  readonly epoch: number;
  /** The captured committed frame index, u32. */
  readonly frame: number;
  /** The captured canvas effect revision, a safe nonnegative integer. */
  readonly revision: number;
}

/** One index point's column and row. */
export interface VideoQueryIndexPoint {
  /** The column index. */
  readonly column: number;
  /** The row index. */
  readonly row: number;
}

/**
 * The exactly shaped public region input. A rectangle carries exactly its
 * two corners, an ellipse exactly its centre and two positive finite
 * radii, and a polygon exactly its 3 to 4,000 vertex points. Any unknown
 * key, missing key, extra key, malformed object or nonfinite scalar
 * rejects locally with a static code 0.
 */
export type VideoQueryRegionShapeInput =
  | {
      readonly kind: "rectangle";
      readonly corner: VideoQueryIndexPoint;
      readonly opposite: VideoQueryIndexPoint;
    }
  | {
      readonly kind: "ellipse";
      readonly center: VideoQueryIndexPoint;
      readonly radiusColumns: number;
      readonly radiusRows: number;
    }
  | {
      readonly kind: "polygon";
      readonly points: readonly VideoQueryIndexPoint[];
    };

/** The public point query input, one u32 integer coordinate pair beside its target. */
export interface VideoQueryPointInput extends VideoQueryTarget {
  /** The column index, an integer in 0 to 4,294,967,295. */
  readonly column: number;
  /** The row index, an integer in 0 to 4,294,967,295. */
  readonly row: number;
}

/** The public region query input, one exactly shaped region beside its target. */
export interface VideoQueryRegionInput extends VideoQueryTarget {
  /** The region selection. */
  readonly region: VideoQueryRegionShapeInput;
}

/**
 * The normalized point request. Every field is an owned frozen scalar
 * snapshot taken at the call. The main side may discard it as soon as the
 * packet is packed.
 */
export interface NormalizedVideoQueryPoint extends VideoQueryTarget {
  /** The request's own discriminant. */
  readonly kind: "point";
  /** The column index, an integer in 0 to 4,294,967,295. */
  readonly column: number;
  /** The row index, an integer in 0 to 4,294,967,295. */
  readonly row: number;
}

/**
 * The normalized region shape as one flat frozen pair storage, x then y
 * per pair. A rectangle and an ellipse each carry exactly four numbers
 * and a polygon carries twice its vertex count. The wire shape number is
 * derived from the discriminant, never stored twice.
 */
export type NormalizedVideoQueryShape =
  | { readonly kind: "rectangle"; readonly pairs: readonly [number, number, number, number] }
  | { readonly kind: "ellipse"; readonly pairs: readonly [number, number, number, number] }
  | { readonly kind: "polygon"; readonly pairs: readonly number[] };

/**
 * The normalized region request. The pairs are the shape's own flat
 * frozen coordinate storage, so packing reads it directly and no extra
 * polygon clone is ever made.
 */
export interface NormalizedVideoQueryRegion extends VideoQueryTarget {
  /** The request's own discriminant. */
  readonly kind: "region";
  /** The flat frozen coordinate pairs of the shape. */
  readonly shape: NormalizedVideoQueryShape;
}

/** One normalized query request, the packer's input. */
export type NormalizedVideoQuery = NormalizedVideoQueryPoint | NormalizedVideoQueryRegion;

/**
 * One channel's population statistics, four owned finite f64 scalars.
 * Negative and above-255 values are preserved exactly as the native read
 * returned them, with no display conversion, clamp or rounding.
 */
export interface VideoQueryChannelStatistics {
  /** The population mean. */
  readonly mean: number;
  /** The population standard deviation. */
  readonly sd: number;
  /** The smallest selected sample. */
  readonly min: number;
  /** The largest selected sample. */
  readonly max: number;
}

/** One successful point read, the raw promoted f32 RGB triple owned and frozen. */
export interface VideoQueryPointRecord {
  /** The row succeeded. */
  readonly ok: true;
  /** The record's private kind, 1. */
  readonly kind: typeof VIDEO_QUERY_KIND_POINT;
  /** The echoed request id. */
  readonly requestId: number;
  /** The echoed column. */
  readonly column: number;
  /** The echoed row. */
  readonly row: number;
  /** The raw RGB triple, `[r, g, b]`, unclipped and unconverted. */
  readonly rgb: readonly [number, number, number];
}

/** One successful region read, the owned frozen scalar statistics. */
export interface VideoQueryRegionRecord {
  /** The row succeeded. */
  readonly ok: true;
  /** The record's private kind, 2. */
  readonly kind: typeof VIDEO_QUERY_KIND_REGION;
  /** The echoed request id. */
  readonly requestId: number;
  /** The selected sample count. */
  readonly count: number;
  /** Always exactly 0, there is no padding channel and no alpha mask. */
  readonly paddingExcluded: 0;
  /** The continuous geometric area in index-pixel units. */
  readonly area: number;
  /** The red channel's statistics. */
  readonly r: VideoQueryChannelStatistics;
  /** The green channel's statistics. */
  readonly g: VideoQueryChannelStatistics;
  /** The blue channel's statistics. */
  readonly b: VideoQueryChannelStatistics;
}

/** One refused record, the native refusal's own code preserved unchanged. */
export interface VideoQueryRefusalRecord {
  /** The row was refused. */
  readonly ok: false;
  /** The record's private kind, 1 or 2. */
  readonly kind: 1 | 2;
  /** The echoed request id. */
  readonly requestId: number;
  /** The native refusal's stable code, preserved unchanged. */
  readonly code: number;
}

/** One decoded readback record. */
export type VideoQueryRecord =
  | VideoQueryPointRecord
  | VideoQueryRegionRecord
  | VideoQueryRefusalRecord;

/** The decoded readback envelope. */
export interface VideoQueryReadback {
  /** The envelope's global code, 0 when rows follow. */
  readonly globalCode: number;
  /** The rows in wire order, empty for a global refusal. */
  readonly records: readonly VideoQueryRecord[];
}

/** The scalar facts one expected readback row must echo. */
export interface VideoQueryExpectedRow {
  /** The request id this row must echo. */
  readonly requestId: number;
  /** The private kind this row must echo, 1 or 2. */
  readonly kind: 1 | 2;
  /** The column a successful point row must echo. */
  readonly column?: number;
  /** The row a successful point row must echo. */
  readonly row?: number;
}

/** The correlations one readback envelope must echo to be adopted. */
export interface VideoQueryExpectation {
  /** The target epoch every row must echo. */
  readonly epoch: number;
  /** The target frame every row must echo. */
  readonly frame: number;
  /** The target revision every row must echo. */
  readonly revision: number;
  /** The expected rows, exactly one per admitted record. */
  readonly rows: readonly VideoQueryExpectedRow[];
}

/** One inspected packet record's scalar correlation facts. */
export interface VideoQueryPacketInspectionRecord {
  /** The record's private kind, 1 or 2. */
  readonly kind: number;
  /** The record's requestId, a safe nonnegative integer. */
  readonly requestId: number;
  /** The record's target epoch. */
  readonly epoch: number;
  /** The record's target frame index. */
  readonly frame: number;
  /** The record's target revision, a safe nonnegative integer. */
  readonly revision: number;
}

/** One inspected packet's envelope structure and scalar correlations. */
export interface VideoQueryPacketInspection {
  /** The packet's exact byte length. */
  readonly byteLength: number;
  /** How many records the packet carries, 0 to 2. */
  readonly recordCount: number;
  /** The records' scalar correlation facts in wire order. */
  readonly records: readonly VideoQueryPacketInspectionRecord[];
}

const INDEX_POINT_KEYS = "column,row";
const RECTANGLE_KEYS = "corner,kind,opposite";
const ELLIPSE_KEYS = "center,kind,radiusColumns,radiusRows";
const POLYGON_KEYS = "kind,points";

function exactKeys(value: object, expected: string): boolean {
  const keys = Reflect.ownKeys(value);
  return keys.every(key => typeof key === "string") && keys.sort().join(",") === expected;
}

/**
 * Read one safe nonnegative integer scalar exactly once and validate it.
 * The read happens before the validation, so a getter is called exactly
 * once no matter which refusal the value takes.
 */
function snapshotSafeInteger(name: string, value: number): number {
  const read = value;
  if (
    typeof read !== "number" ||
    !Number.isInteger(read) ||
    read < 0 ||
    read > VIDEO_QUERY_MAX_SAFE_INTEGER
  ) {
    throw new VideoQueryInputError(`the ${name} is not a safe nonnegative integer`);
  }
  return read;
}

/**
 * Read one u32 scalar exactly once and validate it. Negative, fractional,
 * nonfinite and 2^32 inputs reject here, and a coordinate up to
 * 4,294,967,295 is valid local shape because the actual grid bounds stay
 * native authority.
 */
function snapshotU32(name: string, value: number): number {
  const read = value;
  if (
    typeof read !== "number" ||
    !Number.isInteger(read) ||
    read < 0 ||
    read > VIDEO_QUERY_MAX_U32
  ) {
    throw new VideoQueryInputError(`the ${name} is not an integer inside u32`);
  }
  return read;
}

/** Read one finite f64 scalar exactly once and validate it. */
function snapshotFinite(name: string, value: number): number {
  const read = value;
  if (typeof read !== "number" || !Number.isFinite(read)) {
    throw new VideoQueryInputError(`the ${name} is not a finite number`);
  }
  return read;
}

/**
 * Snapshot one caller index-point object once. The object reference and
 * its keys are read first, then each coordinate exactly once, so a getter
 * that answers differently each time cannot build a mixed point and an
 * unknown or missing key refuses locally.
 */
function snapshotIndexPoint(name: string, value: unknown): { column: number; row: number } {
  const read = value;
  if (typeof read !== "object" || read === null || Array.isArray(read)) {
    throw new VideoQueryInputError(`the ${name} is not an object`);
  }
  if (!exactKeys(read, INDEX_POINT_KEYS)) {
    throw new VideoQueryInputError(`the ${name} carries exactly column and row and no other key`);
  }
  const point = read as VideoQueryIndexPoint;
  const column = point.column;
  const row = point.row;
  return {
    column: snapshotFinite(`${name} column`, column),
    row: snapshotFinite(`${name} row`, row),
  };
}

/** Snapshot the four correlation scalars of one request input exactly once. */
function snapshotTarget(source: VideoQueryTarget): VideoQueryTarget {
  const requestId = source.requestId;
  const epoch = source.epoch;
  const frame = source.frame;
  const revision = source.revision;
  return {
    requestId: snapshotSafeInteger("requestId", requestId),
    epoch: snapshotU32("epoch", epoch),
    frame: snapshotU32("frame", frame),
    revision: snapshotSafeInteger("revision", revision),
  };
}

/** The wire shape number of one normalized region shape. */
function wireShape(shape: NormalizedVideoQueryShape): number {
  switch (shape.kind) {
    case "rectangle":
      return VIDEO_QUERY_SHAPE_RECTANGLE;
    case "ellipse":
      return VIDEO_QUERY_SHAPE_ELLIPSE;
    case "polygon":
      return VIDEO_QUERY_SHAPE_POLYGON;
  }
}

/**
 * Normalize one public point query input, snapshotting every scalar
 * exactly once. The point's column and row are u32 integers on the
 * native converted visible grid, whose first sample centre is index
 * (0, 0). Actual grid bounds stay native authority, so 4,294,967,295 is
 * a valid local shape and 2^32, fractional, negative and nonfinite
 * inputs reject locally with a static code 0.
 */
export function normalizeVideoQueryPoint(input: VideoQueryPointInput): NormalizedVideoQueryPoint {
  try {
    if (typeof input !== "object" || input === null || Array.isArray(input)) {
      throw new VideoQueryInputError("the point query input is not an object");
    }
    const target = snapshotTarget(input);
    const column = input.column;
    const row = input.row;
    const normalized: NormalizedVideoQueryPoint = Object.freeze({
      kind: "point",
      ...target,
      column: snapshotU32("point column", column),
      row: snapshotU32("point row", row),
    });
    return normalized;
  } catch (error) {
    if (error instanceof VideoQueryInputError) throw error;
    throw new VideoQueryInputError("the point query input could not be read");
  }
}

/**
 * Normalize one public region query input, snapshotting the shape and
 * every coordinate and radius exactly once. Rectangle and ellipse carry
 * exactly their named fields and a polygon carries exactly 3 to 4,000
 * points, each an exactly shaped finite-f64 index point. Ellipse radii
 * must be positive finite numbers. Unknown keys, malformed objects,
 * nonfinite scalars and counts outside the polygon range reject locally
 * with a static code 0, without touching any source state.
 */
export function normalizeVideoQueryRegion(input: VideoQueryRegionInput): NormalizedVideoQueryRegion {
  try {
    if (typeof input !== "object" || input === null || Array.isArray(input)) {
      throw new VideoQueryInputError("the region query input is not an object");
    }
    const target = snapshotTarget(input);
    const region = input.region;
    if (typeof region !== "object" || region === null || Array.isArray(region)) {
      throw new VideoQueryInputError("the region is not an object");
    }
    const kind = region.kind;
    if (typeof kind !== "string") {
      throw new VideoQueryInputError("the region kind is not a string");
    }
    let shape: NormalizedVideoQueryShape;
    switch (kind) {
      case "rectangle": {
        if (!exactKeys(region, RECTANGLE_KEYS)) {
          throw new VideoQueryInputError(
            "a rectangle carries exactly kind, corner and opposite and no other key",
          );
        }
        const rectangle = region as VideoQueryRegionShapeInput & {
          kind: "rectangle";
          corner: VideoQueryIndexPoint;
          opposite: VideoQueryIndexPoint;
        };
        const corner = rectangle.corner;
        const opposite = rectangle.opposite;
        const first = snapshotIndexPoint("rectangle corner", corner);
        const second = snapshotIndexPoint("rectangle opposite", opposite);
        shape = Object.freeze({
          kind: "rectangle",
          pairs: Object.freeze<[number, number, number, number]>(
            [first.column, first.row, second.column, second.row],
          ),
        });
        break;
      }
      case "ellipse": {
        if (!exactKeys(region, ELLIPSE_KEYS)) {
          throw new VideoQueryInputError(
            "an ellipse carries exactly kind, center, radiusColumns and radiusRows and no other key",
          );
        }
        const ellipse = region as VideoQueryRegionShapeInput & {
          kind: "ellipse";
          center: VideoQueryIndexPoint;
          radiusColumns: number;
          radiusRows: number;
        };
        const center = ellipse.center;
        const radiusColumns = ellipse.radiusColumns;
        const radiusRows = ellipse.radiusRows;
        const centerSnapshot = snapshotIndexPoint("ellipse center", center);
        const firstRadius = snapshotFinite("ellipse radiusColumns", radiusColumns);
        const secondRadius = snapshotFinite("ellipse radiusRows", radiusRows);
        if (firstRadius <= 0 || secondRadius <= 0) {
          throw new VideoQueryInputError("an ellipse radius is not a positive number");
        }
        shape = Object.freeze({
          kind: "ellipse",
          pairs: Object.freeze<[number, number, number, number]>([
            centerSnapshot.column,
            centerSnapshot.row,
            firstRadius,
            secondRadius,
          ]),
        });
        break;
      }
      case "polygon": {
        if (!exactKeys(region, POLYGON_KEYS)) {
          throw new VideoQueryInputError("a polygon carries exactly kind and points and no other key");
        }
        const polygon = region as VideoQueryRegionShapeInput & {
          kind: "polygon";
          points: readonly VideoQueryIndexPoint[];
        };
        const points = polygon.points;
        if (!Array.isArray(points)) {
          throw new VideoQueryInputError("the polygon points are not an array");
        }
        const count = points.length;
        if (
          !Number.isInteger(count) || count < VIDEO_QUERY_POLYGON_MIN_PAIRS ||
          count > VIDEO_QUERY_POLYGON_MAX_PAIRS
        ) {
          throw new VideoQueryInputError(
            "the polygon carries between 3 and 4000 points and no other count",
          );
        }
        const pairs: number[] = [];
        for (let index = 0; index < count; index += 1) {
          const vertex = points[index];
          const snapshot = snapshotIndexPoint(`polygon point ${index}`, vertex);
          pairs.push(snapshot.column, snapshot.row);
        }
        shape = Object.freeze({ kind: "polygon", pairs: Object.freeze(pairs) });
        break;
      }
      default:
        throw new VideoQueryInputError("the region kind is not rectangle, ellipse or polygon");
    }
    const normalized: NormalizedVideoQueryRegion = Object.freeze({
      kind: "region",
      ...target,
      shape,
    });
    return normalized;
  } catch (error) {
    if (error instanceof VideoQueryInputError) throw error;
    throw new VideoQueryInputError("the region query input could not be read");
  }
}

/**
 * Pack one to two normalized requests into one owned little-endian
 * ArrayBuffer in the private query namespace.
 *
 * The packet carries at most one point record and at most one region
 * record, in either order, with distinct safe request ids and one shared
 * target tuple of epoch, frame and revision. Every id and revision is
 * encoded with checked BigInt u64 conversion and nothing is truncated.
 * The returned ArrayBuffer is allocated at its exact byte length and the
 * pairs are written straight out of the normalized frozen storage, so
 * there is no extra persistent polygon clone after packing and the
 * caller can discard the normalized geometry immediately.
 */
export function packVideoQueryPacket(
  requests: readonly NormalizedVideoQuery[],
): ArrayBuffer {
  const count = requests.length;
  if (count < 1 || count > 2) {
    throw new VideoQueryInputError("a query packet carries one or two records and no other count");
  }
  let total = 0;
  let seenPoint = false;
  let seenRegion = false;
  let target: VideoQueryTarget | null = null;
  for (const request of requests) {
    if (request.kind === "point") {
      if (seenPoint) {
        throw new VideoQueryInputError("a query packet carries at most one point record");
      }
      seenPoint = true;
    } else {
      if (seenRegion) {
        throw new VideoQueryInputError("a query packet carries at most one region record");
      }
      seenRegion = true;
    }
    const requestId = snapshotSafeInteger("requestId", request.requestId);
    const epoch = snapshotU32("epoch", request.epoch);
    const frame = snapshotU32("frame", request.frame);
    const revision = snapshotSafeInteger("revision", request.revision);
    if (target === null) {
      target = { requestId, epoch, frame, revision };
    } else {
      if (target.requestId === requestId) {
        throw new VideoQueryInputError("two records carry the same request id");
      }
      if (target.epoch !== epoch || target.frame !== frame || target.revision !== revision) {
        throw new VideoQueryInputError("the records do not target the same epoch, frame and revision");
      }
    }
    total +=
      request.kind === "point"
        ? VIDEO_QUERY_POINT_RECORD_BYTES
        : VIDEO_QUERY_HEADER_BYTES +
          VIDEO_QUERY_REGION_FIXED_PAYLOAD_BYTES +
          request.shape.pairs.length * 8;
  }
  if (total > VIDEO_QUERY_MAX_PACKET_BYTES) {
    throw new VideoQueryInputError("the packet is above the 65,536-byte raw ceiling");
  }
  const buffer = new ArrayBuffer(total);
  const view = new DataView(buffer);
  let at = 0;
  for (const request of requests) {
    at += writeQueryRecord(view, at, request);
  }
  return buffer;
}

/**
 * Write one record at `at`, little-endian, and return its byte length.
 * The header is kind, viewport and payload length, the common payload is
 * requestId, epoch, frame and revision, and the kind's own fields follow.
 */
function writeQueryRecord(view: DataView, at: number, request: NormalizedVideoQuery): number {
  if (request.kind === "point") {
    view.setUint16(at, VIDEO_QUERY_KIND_POINT, true);
    view.setUint16(at + 2, VIDEO_QUERY_VIEWPORT, true);
    view.setUint32(at + 4, VIDEO_QUERY_POINT_PAYLOAD_BYTES, true);
    view.setBigUint64(at + 8, BigInt(request.requestId), true);
    view.setUint32(at + 16, request.epoch, true);
    view.setUint32(at + 20, request.frame, true);
    view.setBigUint64(at + 24, BigInt(request.revision), true);
    view.setUint32(at + 32, request.column, true);
    view.setUint32(at + 36, request.row, true);
    return VIDEO_QUERY_POINT_RECORD_BYTES;
  }
  const pairs = request.shape.pairs;
  const payload = VIDEO_QUERY_REGION_FIXED_PAYLOAD_BYTES + pairs.length * 8;
  view.setUint16(at, VIDEO_QUERY_KIND_REGION, true);
  view.setUint16(at + 2, VIDEO_QUERY_VIEWPORT, true);
  view.setUint32(at + 4, payload, true);
  view.setBigUint64(at + 8, BigInt(request.requestId), true);
  view.setUint32(at + 16, request.epoch, true);
  view.setUint32(at + 20, request.frame, true);
  view.setBigUint64(at + 24, BigInt(request.revision), true);
  view.setUint32(at + 32, wireShape(request.shape), true);
  view.setUint32(at + 36, pairs.length / 2, true);
  let pairAt = at + VIDEO_QUERY_HEADER_BYTES + VIDEO_QUERY_REGION_FIXED_PAYLOAD_BYTES;
  for (const coordinate of pairs) {
    view.setFloat64(pairAt, coordinate, true);
    pairAt += 8;
  }
  return VIDEO_QUERY_HEADER_BYTES + payload;
}

/**
 * Read one little-endian u64 and refuse any value above the safe
 * JavaScript integer bound, so the shell never sees a rounded id.
 */
function readSafeU64(view: DataView, at: number, name: string): number {
  const value = view.getBigUint64(at, true);
  if (value > BigInt(VIDEO_QUERY_MAX_SAFE_INTEGER)) {
    throw new VideoQueryReadbackError(`the ${name} is above the safe JavaScript integer bound`);
  }
  return Number(value);
}

/** Read one finite f64 and refuse NaN and infinity. */
function readFiniteF64(view: DataView, at: number, name: string): number {
  const value = view.getFloat64(at, true);
  if (!Number.isFinite(value)) {
    throw new VideoQueryReadbackError(`the ${name} is not finite`);
  }
  return value;
}

/** Read one finite f32 and refuse NaN and infinity. */
function readFiniteF32(view: DataView, at: number, name: string): number {
  const value = view.getFloat32(at, true);
  if (!Number.isFinite(value)) {
    throw new VideoQueryReadbackError(`the ${name} is not finite`);
  }
  return value;
}

/**
 * Normalize one readback view to a DataView over exactly its own bytes,
 * whether the caller handed over an ArrayBuffer or a view of one.
 */
function asDataView(bytes: ArrayBuffer | ArrayBufferView): DataView {
  if (bytes instanceof ArrayBuffer) {
    return new DataView(bytes);
  }
  return new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
}

/**
 * Decode one native readback envelope with an exact length walk against
 * the expected scalar correlations.
 *
 * The envelope begins with a 12-byte prefix of version, global code and
 * record count and is at most 224 bytes. A nonzero global code is a
 * native global refusal and must carry zero records and exactly the
 * prefix. Otherwise each row is walked by its own declared payload
 * length, never by an assumed equal row size, and must echo exactly the
 * expected correlations: the record count, kinds, request ids with no
 * duplicate and no foreign id and none missing, the target epoch, frame
 * and revision, and a successful point's own coordinates. A successful
 * point row's payload is exactly 52 bytes and a successful region row's
 * is exactly 144, a refusal row's is exactly 32, the ok field is exactly
 * 0 or 1, a success carries code 0, a region's paddingExcluded is
 * exactly 0 and every successful value is finite. Any other shape
 * refuses locally with a static code 0 and nothing is adopted.
 */
export function decodeVideoQueryReadback(
  bytes: ArrayBuffer | ArrayBufferView,
  expected: VideoQueryExpectation,
): VideoQueryReadback {
  const view = asDataView(bytes);
  const total = view.byteLength;
  if (total < VIDEO_QUERY_READBACK_PREFIX_BYTES) {
    throw new VideoQueryReadbackError("the readback is shorter than its 12-byte prefix");
  }
  if (total > VIDEO_QUERY_READBACK_MAX_BYTES) {
    throw new VideoQueryReadbackError("the readback is above its 224-byte maximum");
  }
  const version = view.getUint32(0, true);
  if (version !== VIDEO_QUERY_READBACK_VERSION) {
    throw new VideoQueryReadbackError("the readback version is not 1");
  }
  const globalCode = view.getUint32(4, true);
  const recordCount = view.getUint32(8, true);
  if (globalCode !== 0) {
    if (globalCode > VIDEO_ERROR_CODES.QueryAllocation) {
      throw new VideoQueryReadbackError("the global refusal code is not in the video catalogue");
    }
    if (recordCount !== 0) {
      throw new VideoQueryReadbackError("a global refusal carries no records");
    }
    if (total !== VIDEO_QUERY_READBACK_PREFIX_BYTES) {
      throw new VideoQueryReadbackError("a global refusal is exactly the 12-byte prefix");
    }
    return Object.freeze({ globalCode, records: Object.freeze([]) });
  }
  if (recordCount < 1 || recordCount > 2 || recordCount !== expected.rows.length) {
    throw new VideoQueryReadbackError("the readback does not carry exactly the expected records");
  }
  const expectations = new Map<number, VideoQueryExpectedRow>();
  const kinds = new Set<number>();
  for (const row of expected.rows) {
    if (expectations.has(row.requestId) || kinds.has(row.kind) ||
        (row.kind !== VIDEO_QUERY_KIND_POINT && row.kind !== VIDEO_QUERY_KIND_REGION)) {
      throw new VideoQueryReadbackError("the expectation repeats or misnames a query kind or id");
    }
    kinds.add(row.kind);
    expectations.set(row.requestId, row);
  }
  const records: VideoQueryRecord[] = [];
  let at = VIDEO_QUERY_READBACK_PREFIX_BYTES;
  for (let index = 0; index < recordCount; index += 1) {
    at += decodeQueryRow(view, at, total, expected, expectations, records);
  }
  if (at !== total) {
    throw new VideoQueryReadbackError("the readback carries trailing bytes after its last record");
  }
  if (expectations.size !== 0) {
    throw new VideoQueryReadbackError("the readback omits an issued record");
  }
  return Object.freeze({ globalCode, records: Object.freeze(records) });
}

/**
 * Decode one readback row at `at` and append its record. The row's own
 * declared payload length decides the walk, so a success and a refusal
 * never assume equal row sizes, and the walk must land exactly on the
 * row's end.
 */
function decodeQueryRow(
  view: DataView,
  at: number,
  total: number,
  expected: VideoQueryExpectation,
  expectations: Map<number, VideoQueryExpectedRow>,
  records: VideoQueryRecord[],
): number {
  if (at + VIDEO_QUERY_HEADER_BYTES > total) {
    throw new VideoQueryReadbackError("the readback ends inside a record header");
  }
  const kind = view.getUint16(at, true);
  const viewport = view.getUint16(at + 2, true);
  const payloadLen = view.getUint32(at + 4, true);
  if (kind !== VIDEO_QUERY_KIND_POINT && kind !== VIDEO_QUERY_KIND_REGION) {
    throw new VideoQueryReadbackError("the record kind is neither 1 nor 2");
  }
  if (viewport !== VIDEO_QUERY_VIEWPORT) {
    throw new VideoQueryReadbackError("the record viewport is not the private query viewport");
  }
  const rowEnd = at + VIDEO_QUERY_HEADER_BYTES + payloadLen;
  if (rowEnd > total) {
    throw new VideoQueryReadbackError("the readback ends inside a record payload");
  }
  if (payloadLen < VIDEO_QUERY_REFUSAL_ROW_PAYLOAD) {
    throw new VideoQueryReadbackError("the record payload is shorter than its common fields");
  }
  const requestId = readSafeU64(view, at + 8, "requestId");
  const expectation = expectations.get(requestId);
  if (expectation === undefined) {
    throw new VideoQueryReadbackError("the record's request id is not one the caller issued");
  }
  if (expectation.kind !== kind) {
    throw new VideoQueryReadbackError("the record's kind does not match its request");
  }
  expectations.delete(requestId);
  const ok = view.getUint32(at + 16, true);
  const code = view.getUint32(at + 20, true);
  const epoch = view.getUint32(at + 24, true);
  const frame = view.getUint32(at + 28, true);
  const revision = readSafeU64(view, at + 32, "revision");
  if (ok !== 0 && ok !== 1) {
    throw new VideoQueryReadbackError("the record's ok field is neither 0 nor 1");
  }
  if (ok === 1 && code !== 0) {
    throw new VideoQueryReadbackError("a successful record carries a nonzero code");
  }
  if (ok === 0 && (code === 0 || code > VIDEO_ERROR_CODES.QueryAllocation)) {
    throw new VideoQueryReadbackError("a refusal record carries a nonzero video catalogue code");
  }
  if (epoch !== expected.epoch || frame !== expected.frame || revision !== expected.revision) {
    throw new VideoQueryReadbackError("the record does not echo its captured target");
  }
  if (ok === 0) {
    if (payloadLen !== VIDEO_QUERY_REFUSAL_ROW_PAYLOAD) {
      throw new VideoQueryReadbackError("a refusal record's payload is not exactly 32 bytes");
    }
    records.push(
      Object.freeze({
        ok: false,
        kind,
        requestId,
        code,
      }),
    );
    return rowEnd - at;
  }
  if (kind === VIDEO_QUERY_KIND_POINT) {
    if (payloadLen !== VIDEO_QUERY_POINT_ROW_PAYLOAD) {
      throw new VideoQueryReadbackError("a successful point record's payload is not exactly 52 bytes");
    }
    const column = view.getUint32(at + 40, true);
    const row = view.getUint32(at + 44, true);
    if (expectation.column !== column || expectation.row !== row) {
      throw new VideoQueryReadbackError("a successful point record does not echo its own coordinates");
    }
    const r = readFiniteF32(view, at + 48, "red sample");
    const g = readFiniteF32(view, at + 52, "green sample");
    const b = readFiniteF32(view, at + 56, "blue sample");
    records.push(
      Object.freeze({
        ok: true,
        kind: VIDEO_QUERY_KIND_POINT,
        requestId,
        column,
        row,
        rgb: Object.freeze<[number, number, number]>([r, g, b]),
      }),
    );
    return rowEnd - at;
  }
  if (payloadLen !== VIDEO_QUERY_REGION_ROW_PAYLOAD) {
    throw new VideoQueryReadbackError("a successful region record's payload is not exactly 144 bytes");
  }
  const count = view.getUint32(at + 40, true);
  const paddingExcluded = view.getUint32(at + 44, true);
  if (paddingExcluded !== 0) {
    throw new VideoQueryReadbackError("the paddingExcluded field is not exactly 0");
  }
  const area = readFiniteF64(view, at + 48, "area");
  const r = decodeChannelStatistics(view, at + 56, "red");
  const g = decodeChannelStatistics(view, at + 88, "green");
  const b = decodeChannelStatistics(view, at + 120, "blue");
  records.push(
    Object.freeze({
      ok: true,
      kind: VIDEO_QUERY_KIND_REGION,
      requestId,
      count,
      paddingExcluded: 0,
      area,
      r,
      g,
      b,
    }),
  );
  return rowEnd - at;
}

/** Decode one channel's four finite f64 statistics. */
function decodeChannelStatistics(
  view: DataView,
  at: number,
  name: string,
): VideoQueryChannelStatistics {
  const mean = readFiniteF64(view, at, `${name} mean`);
  const sd = readFiniteF64(view, at + 8, `${name} sd`);
  const min = readFiniteF64(view, at + 16, `${name} min`);
  const max = readFiniteF64(view, at + 24, `${name} max`);
  return Object.freeze({ mean, sd, min, max });
}

/**
 * Inspect one packed query packet's envelope structure and scalar
 * correlations, the worker-side check.
 *
 * The inspection reads only the 8-byte headers and each record's 24-byte
 * common correlation payload, at most two records, and never reads a
 * shape, a count or a coordinate pair, so no polygon coordinate object
 * graph is ever recreated on the worker side. Full geometry and content
 * validation stays native. A structurally impossible envelope refuses
 * locally with a static code 0.
 */
export function inspectVideoQueryPacket(
  bytes: ArrayBuffer | ArrayBufferView,
): VideoQueryPacketInspection {
  const view = asDataView(bytes);
  const total = view.byteLength;
  if (total === 0 || total > VIDEO_QUERY_MAX_PACKET_BYTES) {
    throw new VideoQueryReadbackError("the packet is above the 65,536-byte raw ceiling");
  }
  const records: VideoQueryPacketInspectionRecord[] = [];
  let seenPoint = false;
  let seenRegion = false;
  let at = 0;
  while (at < total) {
    if (records.length === 2) {
      throw new VideoQueryReadbackError("the packet carries more than two records");
    }
    if (total - at < VIDEO_QUERY_HEADER_BYTES) {
      throw new VideoQueryReadbackError("the packet ends inside a record header");
    }
    const kind = view.getUint16(at, true);
    const viewport = view.getUint16(at + 2, true);
    const payloadLen = view.getUint32(at + 4, true);
    if (kind !== VIDEO_QUERY_KIND_POINT && kind !== VIDEO_QUERY_KIND_REGION) {
      throw new VideoQueryReadbackError("the record kind is neither 1 nor 2");
    }
    if (viewport !== VIDEO_QUERY_VIEWPORT) {
      throw new VideoQueryReadbackError("the record viewport is not the private query viewport");
    }
    if (kind === VIDEO_QUERY_KIND_POINT) {
      if (seenPoint) {
        throw new VideoQueryReadbackError("the packet carries a second point record");
      }
      seenPoint = true;
    } else {
      if (seenRegion) {
        throw new VideoQueryReadbackError("the packet carries a second region record");
      }
      seenRegion = true;
    }
    const recordEnd = at + VIDEO_QUERY_HEADER_BYTES + payloadLen;
    if (recordEnd > total) {
      throw new VideoQueryReadbackError("the packet ends inside a record payload");
    }
    if (payloadLen < VIDEO_QUERY_COMMON_PAYLOAD_BYTES) {
      throw new VideoQueryReadbackError("the record payload is shorter than its common fields");
    }
    const requestId = readSafeU64(view, at + 8, "requestId");
    const epoch = view.getUint32(at + 16, true);
    const frame = view.getUint32(at + 20, true);
    const revision = readSafeU64(view, at + 24, "revision");
    const first = records[0];
    if (first !== undefined && (first.requestId === requestId || first.epoch !== epoch ||
        first.frame !== frame || first.revision !== revision)) {
      throw new VideoQueryReadbackError("the records repeat an id or do not share one target");
    }
    records.push(
      Object.freeze({
        kind,
        requestId,
        epoch,
        frame,
        revision,
      }),
    );
    at = recordEnd;
  }
  return Object.freeze({
    byteLength: total,
    recordCount: records.length,
    records: Object.freeze(records),
  });
}
