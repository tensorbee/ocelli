/**
 * The shared WFM1 waveform record parser. F-265 design plan Scope items 2
 * and 3, the record layout and the parser portion of the shared module.
 *
 * The WFM1 record is the one little-endian layout the native server and the
 * decode build produce and this module reads:
 *
 * ```text
 * [0..4)    u32 magic 0x314D4657, the ASCII bytes "WFM1"
 * [4..8)    u32 header_length, the padded length, at most 65536
 * [8..8+header_length)  header JSON, UTF-8, one object, padded with spaces
 *                        (0x20) to a multiple of 4
 * [8+header_length..)   f32 calibrated samples, channel-major, and the
 *                        offset 8 + header_length is a multiple of 4
 * ```
 *
 * The parser validates the magic, the header length bound, the alignment of
 * the body offset, strict UTF-8 and one JSON object matching the Scope 2
 * schema, the scalar types with no coercion and no guessed defaults, the
 * positive bounded sample and channel counts with a checked total of at most
 * `WAVEFORM_MAX_SAMPLES`, and the exact body byte count, all before the
 * sample `Float32Array` is built. Calibration happened exactly once, in the
 * native reader, before the record was written. This module does not
 * calibrate, does not normalize or invent units, and does not apply
 * `displayScaleMmPerS`, which is carried and not applied per the plan's
 * decision D3. Later draw and readout grouping uses a channel status of
 * UNCALIBRATED per the plan, which is why the status rides the header raw.
 *
 * Refusal codes. The plan's Scope item 3 sentence attaches
 * "waveform-record on any failure" to the framing checks, and a WFM1 record
 * exists only after the native reader accepted the instance, so the DICOM
 * level conditions the native codes name, `waveform-count`,
 * `waveform-too-large`, `waveform-truncated` and `waveform-extra`, cannot
 * arise here. This parser therefore refuses under four codes of the same
 * family the shell switches on:
 *
 * - `waveform-record`, every framing and header schema failure: the magic,
 *   the header length bound and overrun, the body offset alignment, strict
 *   UTF-8, the JSON object and its schema, scalar types, the optional
 *   `parseCount` positive u32 bound, the sample and channel count and
 *   total bound checks and the exact body byte count.
 * - `waveform-frequency`, a sampling frequency that is present but not a
 *   finite positive number, or a reciprocal sample interval or record
 *   duration that is not finite positive, per Scope item 1's time axis
 *   rules.
 * - `waveform-skew`, a channel time offset or final sample time that is not
 *   finite, per the same paragraph's classification by offending input.
 * - `waveform-calibration`, a non-padding sample that is not finite.
 *   Infinity never parses, because the reader maps padding to NaN only. NaN
 *   parses only when the header carries `paddingValue`, the raw padding
 *   evidence the record's producer writes for C.10.9.1.6 padding samples.
 *
 * Error messages are structural sentences. No raw header value, label,
 * status or sample value is ever placed in a message, so a surfaced refusal
 * cannot become a side channel for record contents.
 *
 * Memory ownership. The record arrives as a caller-owned `ArrayBuffer`,
 * transferred once from a worker or received from a route, never as a view
 * over wasm linear memory, so the DataView and header byte views here are
 * safe and no lint exemption applies. The returned `samples` is one
 * zero-copy `Float32Array` view over the record buffer at the aligned body
 * offset, which is what the record's alignment rule exists to allow. There
 * is no second full sample copy. The bounded memory accounting is truthful:
 * the header views are reachable only inside this call, the sample view is
 * the one live view, and it keeps the record buffer alive, which the holder
 * of the record already keeps alive.
 *
 * Bounded slice note. This file carries the parser portion of Scope item 3
 * plus the helper slice of the draw API: the `WaveformView` state,
 * `defaultWaveformView`, `columnExtremes`, `paperGridPx` and `timeGridPx`,
 * now extended with the draw clarification's draw-storage prerequisite.
 * `WaveformView` carries the optional `showGrid` and `lineWidth` style
 * fields the default view returns explicitly, and the three helpers accept
 * optional caller-owned output storage, the shared `WaveformGridPx` shape
 * for the two grid helpers, writing and returning it by identity on every
 * return path while the fresh-result API and every arithmetic gold stay
 * unchanged. Preparation, quantity grouping and the full-resolution
 * background, grid, baseline, trace and prepared-label drawing are
 * implemented below, including AC18 column decimation. Consumer routes
 * remain later slices; `readWaveformPoint` and
 * `caliperReadout` are already implemented and tested in this module,
 * with their viewer integration still open, so they are not on the
 * later-slice list. Per the bounded slice
 * instruction, producer and viewer routing remain separate components.
 * The shared API is now exported by `packages/core/src/index.ts` with the
 * serving `LIBRARY_FILES` closure updated together. Export and discovery
 * do not establish local or remote viewer integration.
 */

/** The total sample bound, `WAVEFORM_MAX_SAMPLES`, F-265 Scope item 1. */
export const WAVEFORM_MAX_SAMPLES = 4_194_304;

/** The header region bound, Scope item 2's at most 65536 bytes. */
const HEADER_MAX_BYTES = 65_536;

/** The little-endian u32 at offset 0, the ASCII bytes "WFM1". */
const MAGIC = 0x314d_4657;

/** The header fields of Scope item 2, `parseCount` the only optional one. */
const HEADER_KEYS: readonly string[] = [
  "samplingFrequency",
  "samples",
  "multiplexGroupLabel",
  "sampleInterpretation",
  "bitsAllocated",
  "displayScaleMmPerS",
  "paddingValue",
  "channels",
  "parseCount",
];

/** The per channel fields of Scope item 2, all required, `status` nullable. */
const CHANNEL_KEYS: readonly string[] = [
  "label",
  "unit",
  "timeOffsetSeconds",
  "status",
];

/**
 * The refusal codes of the WFM1 parser, the `waveform-` family the shell
 * switches on. The message is for a person, the code is the contract.
 */
export type WaveformErrorCode =
  | "waveform-record"
  | "waveform-frequency"
  | "waveform-skew"
  | "waveform-calibration";

/** One coded WFM1 parse refusal raised by this module. */
export class WaveformRecordError extends Error {
  readonly code: WaveformErrorCode;

  constructor(code: WaveformErrorCode, message: string) {
    super(message);
    this.name = "WaveformRecordError";
    this.code = code;
  }
}

/** One approved channel record, in the order the header carries it. */
export interface WaveformChannel {
  /** The resolved channel label, the reader's Channel Label fallback order. */
  readonly label: string;
  /** The UCUM code value, empty when the channel is carried raw. */
  readonly unit: string;
  /** The channel's time offset in seconds, the skew conversion plus offset. */
  readonly timeOffsetSeconds: number;
  /** The channel's (003A,0205) values joined with a backslash, or null. */
  readonly status: string | null;
}

/** The Scope 2 header, one object, carried as parsed and never rewritten. */
export interface WaveformHeader {
  readonly samplingFrequency: number;
  readonly samples: number;
  readonly multiplexGroupLabel: string;
  /** Exactly "SS", 16-bit, the only form the display admits. */
  readonly sampleInterpretation: string;
  /** Exactly 16. */
  readonly bitsAllocated: number;
  /** Carried and not applied by the draw, null when the file names none. */
  readonly displayScaleMmPerS: number | null;
  /** The raw u16 padding word, or null when the file names none. */
  readonly paddingValue: number | null;
  readonly channels: readonly WaveformChannel[];
  /**
   * Present only on a record the decode build wrote, the bounded parse
   * count, a positive u32 at most 4294967295, the width of the F-202
   * record field whose meaning this header field carries. Never invented:
   * a local route record has no `parseCount` key and the parsed header
   * carries no default for it.
   */
  readonly parseCount?: number;
}

function refuse(code: WaveformErrorCode, message: string): never {
  throw new WaveformRecordError(code, message);
}

function isPlainObject(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function refuseUnknownKeys(
  raw: Record<string, unknown>,
  keys: readonly string[],
  sentence: string,
): void {
  for (const key of Object.keys(raw)) {
    if (!keys.includes(key)) {
      refuse("waveform-record", `${sentence} carries a field the WFM1 schema does not define`);
    }
  }
}

function stringField(raw: Record<string, unknown>, key: string): string {
  const value = raw[key];
  if (typeof value !== "string") {
    refuse("waveform-record", `the header field ${key} is not a string`);
  }
  return value;
}

function positiveIntegerField(raw: Record<string, unknown>, key: string): number {
  const value = raw[key];
  if (typeof value !== "number" || !Number.isInteger(value) || value < 1) {
    refuse("waveform-record", `the header field ${key} is not a positive integer`);
  }
  return value;
}

/**
 * Validate the parsed JSON as the Scope 2 header and carry it as parsed.
 *
 * Scalar types are exact. There is no `Number()` coercion, no guessed
 * default and no tolerated absent required field. A present but unusable
 * number is classified later, in the time axis pass, where the plan's
 * frequency and skew codes apply.
 */
function headerObject(value: unknown): WaveformHeader {
  if (!isPlainObject(value)) {
    refuse("waveform-record", "the header is not one JSON object");
  }
  const raw = value;
  refuseUnknownKeys(raw, HEADER_KEYS, "the header");

  const frequency = raw["samplingFrequency"];
  if (typeof frequency !== "number") {
    refuse("waveform-record", "the header field samplingFrequency is not a number");
  }
  const samples = positiveIntegerField(raw, "samples");
  const multiplexGroupLabel = stringField(raw, "multiplexGroupLabel");
  const interpretation = stringField(raw, "sampleInterpretation");
  if (interpretation !== "SS") {
    refuse("waveform-record", "the header does not declare the SS sample interpretation");
  }
  const bits = positiveIntegerField(raw, "bitsAllocated");
  if (bits !== 16) {
    refuse("waveform-record", "the header does not declare 16 bits allocated");
  }

  const scale = raw["displayScaleMmPerS"];
  if (scale !== null && (typeof scale !== "number" || !Number.isFinite(scale))) {
    refuse("waveform-record", "the header field displayScaleMmPerS is neither null nor a finite number");
  }
  const padding = raw["paddingValue"];
  if (
    padding !== null &&
    (typeof padding !== "number" || !Number.isInteger(padding) || padding < 0 || padding > 0xffff)
  ) {
    refuse("waveform-record", "the header field paddingValue is neither null nor a u16");
  }
  let parseCount: number | undefined;
  if (raw["parseCount"] !== undefined) {
    const count = raw["parseCount"];
    // F-265 Scope item 2 gives this field the meaning of F-202's record
    // field at offset 68, which is explicitly u32, so a present value is a
    // positive u32 and nothing wider. Number.isInteger alone also accepts
    // 1e100 and a JSON integer past 2^53 that JSON.parse has already
    // rounded to a representable double, both of which would carry an
    // impossible or silently altered counter as parse provenance.
    if (
      typeof count !== "number" ||
      !Number.isInteger(count) ||
      count < 1 ||
      count > 0xffff_ffff
    ) {
      refuse("waveform-record", "the header field parseCount is not a positive u32");
    }
    parseCount = count;
  }

  const entries = raw["channels"];
  if (!Array.isArray(entries) || entries.length < 1) {
    refuse("waveform-record", "the header does not carry a nonempty channel list");
  }
  const channels = entries.map((entry) => {
    if (!isPlainObject(entry)) {
      refuse("waveform-record", "a channel entry is not one object");
    }
    refuseUnknownKeys(entry, CHANNEL_KEYS, "a channel entry");
    const label = stringField(entry, "label");
    const unit = stringField(entry, "unit");
    const offset = entry["timeOffsetSeconds"];
    if (typeof offset !== "number") {
      refuse("waveform-record", "a channel field timeOffsetSeconds is not a number");
    }
    const status = entry["status"];
    if (status !== null && typeof status !== "string") {
      refuse("waveform-record", "a channel field status is neither a string nor null");
    }
    return { label, unit, timeOffsetSeconds: offset, status };
  });

  const total = channels.length * samples;
  if (!Number.isSafeInteger(total) || total > WAVEFORM_MAX_SAMPLES) {
    refuse("waveform-record", "the declared sample total exceeds the record bound");
  }

  return {
    samplingFrequency: frequency,
    samples,
    multiplexGroupLabel,
    sampleInterpretation: interpretation,
    bitsAllocated: bits,
    displayScaleMmPerS: scale === null ? null : scale,
    paddingValue: padding === null ? null : padding,
    channels,
    ...(parseCount === undefined ? {} : { parseCount }),
  };
}

/**
 * Parse one WFM1 record into its approved header and its calibrated
 * channel-major samples.
 *
 * The check order is the contract of Scope item 3: framing, then strict
 * header decode and schema, then the time axis invariants of Scope item 1,
 * then the exact body byte count, and only then the sample view and its
 * finiteness scan, so no typed sample array is built for a refused record
 * and no drawable signal escapes a refusal. The scan runs over the view
 * because the samples are only readable once the counts are known, and a
 * scan refusal still refuses the whole call, so nothing drawable is
 * returned. The parse is stateless, a valid record parses after any refusal.
 */
export function parseWaveformRecord(record: ArrayBuffer): {
  header: WaveformHeader;
  samples: Float32Array;
} {
  if (record.byteLength < 8) {
    refuse("waveform-record", "the record is shorter than the eight byte prefix");
  }
  const view = new DataView(record);
  if (view.getUint32(0, true) !== MAGIC) {
    refuse("waveform-record", "the record magic is not WFM1");
  }
  const headerLength = view.getUint32(4, true);
  if (headerLength > HEADER_MAX_BYTES) {
    refuse("waveform-record", "the header length is over the record bound");
  }
  const bodyStart = 8 + headerLength;
  if (bodyStart > record.byteLength) {
    refuse("waveform-record", "the header length overruns the record");
  }
  if (bodyStart % 4 !== 0) {
    refuse("waveform-record", "the sample body offset is not a multiple of four");
  }

  const headerBytes = new Uint8Array(record, 8, headerLength);
  let text: string;
  try {
    text = new TextDecoder("utf-8", { fatal: true }).decode(headerBytes);
  } catch {
    refuse("waveform-record", "the header is not valid UTF-8");
  }
  let parsed: unknown;
  try {
    parsed = JSON.parse(text);
  } catch {
    refuse("waveform-record", "the header is not valid JSON");
  }
  const header = headerObject(parsed);

  const interval = 1 / header.samplingFrequency;
  if (!Number.isFinite(interval) || interval <= 0) {
    refuse("waveform-frequency", "the sample interval is not a finite positive number");
  }
  const duration = header.samples / header.samplingFrequency;
  if (!Number.isFinite(duration) || duration <= 0) {
    refuse("waveform-frequency", "the record duration is not a finite positive number");
  }
  for (const channel of header.channels) {
    const finalTime = channel.timeOffsetSeconds + (header.samples - 1) / header.samplingFrequency;
    if (!Number.isFinite(finalTime)) {
      refuse("waveform-skew", "a channel time offset or final sample time is not finite");
    }
  }

  const expectedBytes = header.channels.length * header.samples * 4;
  const actualBytes = record.byteLength - bodyStart;
  if (actualBytes !== expectedBytes) {
    refuse("waveform-record", "the sample body byte count does not match the declared counts");
  }

  // One zero-copy view at the aligned body offset. The record's alignment
  // rule exists so this view can be built without a second full sample
  // copy, and the samples read as little-endian f32, which is the record's
  // byte order and the byte order of every engine the record reaches.
  const samples = new Float32Array(record, bodyStart, header.channels.length * header.samples);

  // NaN is reserved for C.10.9.1.6 padding, and only the header's raw
  // paddingValue is the evidence that padding exists in this record. A
  // non-padding sample must be finite, the reader's calibration rule, so
  // Infinity refuses even when padding evidence is present.
  const paddingEvidence = header.paddingValue !== null;
  for (const sample of samples) {
    if (Number.isNaN(sample)) {
      if (!paddingEvidence) {
        refuse("waveform-calibration", "a sample is NaN without the header padding evidence that reserves NaN for padding");
      }
    } else if (!Number.isFinite(sample)) {
      refuse("waveform-calibration", "a non-padding sample is not finite");
    }
  }

  return { header, samples };
}

/**
 * One view of the recording, F-265 Scope item 3 item 7, with the draw
 * clarification's optional style fields. The time unit of every time field
 * is seconds. `amplitudeOffset` is accumulated vertical pan in device
 * pixels, positive up, changed by drag only and never by a zoom.
 *
 * `showGrid` and `lineWidth` are the approved additive shape. A missing
 * value means the default, true and 1 respectively, so every existing
 * five-field caller keeps its meaning. `lineWidth` is positive finite
 * DEVICE pixels applied to the traces only, the baseline stroke stays 2
 * and the grid strokes stay 1, and the draw applies no DPR multiplier
 * because deviceWidth and deviceHeight already are device pixels. The
 * fields are stylistic and carry no usability policy: an ABSENT value
 * means the approved default just stated, true and 1 respectively, and
 * only an invalid SUPPLIED value takes the no-touch draw disposition.
 * Readout and caliper never read the style fields and are unaffected by
 * them, and `usableView` does not read them either.
 */
export interface WaveformView {
  /** The first visible time, seconds from the record's time origin. */
  timeStart: number;
  /** The width of the visible window, seconds. */
  timeSpan: number;
  /** The amplitude zoom, multiplying the group fit's pixels per unit. */
  amplitudeScale: number;
  /** The vertical pan in device pixels, positive up. */
  amplitudeOffset: number;
  /** Per channel visibility, in the header's channel order. */
  visible: boolean[];
  /** Both grid colours drawn, default true when absent. */
  showGrid?: boolean;
  /** The trace stroke width in device pixels, default 1 when absent. */
  lineWidth?: number;
}

/**
 * The default full-duration fit, the neutral reset state, per Scope item 3's
 * D3 and N8: `timeStart = min_c(offset_c)` and the span the difference-first
 * form `(max_c(offset_c) - min_c(offset_c)) + samples / fs`, which carries
 * the same full-duration window as the mathematical formula while staying
 * representable where addition-first order is not: at an exact 2^53 offset
 * with a one second duration, `2^53 + 1` rounds back to `2^53` under binary64
 * ties-to-even and would cancel to span 0. The latest lane's offset tail is
 * still included and an earliest negative offset still widens the window
 * backwards. Offsets the parser accepts individually can still have an
 * unrepresentable aggregate span, so the result is validated finite positive
 * and refused `waveform-skew`, the classification by offending offset input,
 * with a structural message, rather than returning a drawable view with an
 * infinite span. `displayScaleMmPerS` is carried in the header and never
 * applied here. Amplitude starts at scale 1, offset 0, every channel
 * visible, and the style fields are returned explicitly as `showGrid` true
 * and `lineWidth` 1 so the reset control restores them as well as the
 * neutral view fields, per the draw clarification.
 */
export function defaultWaveformView(header: WaveformHeader): WaveformView {
  let earliest = Infinity;
  let latest = -Infinity;
  for (const channel of header.channels) {
    earliest = Math.min(earliest, channel.timeOffsetSeconds);
    latest = Math.max(latest, channel.timeOffsetSeconds);
  }
  const timeSpan = latest - earliest + header.samples / header.samplingFrequency;
  if (!Number.isFinite(timeSpan) || timeSpan <= 0) {
    refuse(
      "waveform-skew",
      "the channel offsets do not produce a finite positive default recording span",
    );
  }
  return {
    timeStart: earliest,
    timeSpan,
    amplitudeScale: 1,
    amplitudeOffset: 0,
    visible: header.channels.map(() => true),
    showGrid: true,
    lineWidth: 1,
  };
}

/**
 * The minimum and maximum sample indexes of one device column, the AC18
 * decimation primitive. The range is half-open, `[startIndex, endIndex)`,
 * and the tuple is `[minimumIndex, maximumIndex]`, the two identities, which
 * the draw later visits in ascending sample order. Only finite samples are
 * scanned, NaN padding never becomes an extremum, and a column with no
 * finite sample returns `[-1, -1]`, the documented non-sample sentinel the
 * draw must answer by stroking nothing and bridging no gap. A column with
 * one finite sample returns its index twice. Ties keep the earliest index.
 * The scan allocates nothing.
 *
 * The optional `out` is the caller-owned output storage of the draw
 * clarification. When it is supplied the same tuple is reset and written on
 * EVERY return path, including the sentinel, and returned by identity, so
 * the draw's prepared storage is reused across redraws without
 * construction. When it is absent the original fresh-tuple API is
 * preserved exactly. The scan itself is one shared body over local scalars,
 * and the tuple is constructed only on the fresh path, never when storage
 * is provided.
 */
export function columnExtremes(
  samples: Float32Array,
  startIndex: number,
  endIndex: number,
  out?: [number, number],
): [number, number] {
  const begin = Math.max(0, Math.min(startIndex, samples.length));
  const end = Math.max(begin, Math.min(endIndex, samples.length));
  let minIndex = -1;
  let maxIndex = -1;
  let minimum = Infinity;
  let maximum = -Infinity;
  for (let index = begin; index < end; index += 1) {
    const value = samples[index];
    if (value === undefined || !Number.isFinite(value)) {
      continue;
    }
    if (value < minimum) {
      minimum = value;
      minIndex = index;
    }
    if (value > maximum) {
      maximum = value;
      maxIndex = index;
    }
  }
  if (out === undefined) {
    return [minIndex, maxIndex];
  }
  out[0] = minIndex;
  out[1] = maxIndex;
  return out;
}

/** The 8 device pixel floor of round 1's D5, Ocelli's device-space rule. */
const GRID_FLOOR_PX = 8;

/** Cornerstone's lane factor, `pxPerUnit = laneHeight / (range * 1.25)`. */
const LANE_FACTOR = 1.25;

/** The adaptive rule's starting step, 100 of the group's fixed unit. */
const ADAPTIVE_STEP_UNITS = 100;

/** The voltage paper rule's minor and major, in the group's fixed uV. */
const VOLTAGE_MINOR_UV = 100;
const VOLTAGE_MAJOR_UV = 500;

/**
 * The one structural shape both grid helpers return and the draw
 * clarification's caller-owned output storage accepts, shared by
 * `paperGridPx` and `timeGridPx` so the draw can hold one reusable storage
 * object per pitch kind. A null spacing means the draw lays no line at that
 * pitch. The shape is structural, the two helpers own their arithmetic.
 */
export interface WaveformGridPx {
  /** The minor pitch in device pixels, or null for no minor lines. */
  minorPx: number | null;
  /** The major pitch in device pixels, or null for no major lines. */
  majorPx: number | null;
}

/**
 * The shared single exit of both grid helpers, the provided-output rule of
 * the draw clarification. With storage the same object is reset and written
 * on every return path, including each null disposition, and returned by
 * identity. Without storage one fresh object is constructed, the original
 * API. The helpers compute their pitches into local scalars first, so the
 * object is constructed only on the fresh path, never when storage is
 * provided, and no `Object.assign` merge ever runs.
 */
function emitGridPx(
  out: WaveformGridPx | undefined,
  minorPx: number | null,
  majorPx: number | null,
): WaveformGridPx {
  if (out === undefined) {
    return { minorPx, majorPx };
  }
  out.minorPx = minorPx;
  out.majorPx = majorPx;
  return out;
}

/**
 * The horizontal amplitude grid spacings for one quantity group, item 8 and
 * AC29. The caller owns the group fit and passes an already normalised
 * group: `unit` is the group key, fixed per quantity, and `groupRange` is
 * the group's fixed-unit union range with the `Math.max(1, range)` floor and
 * the flat-union `[-1, 1]` fallback already applied before this call. This
 * function never derives a group, converts a unit or guesses a range.
 *
 * The voltage group, keyed exactly `uV`, draws fixed paper lines at 100 uV
 * minor and 500 uV major. Every other group, uncalibrated included, draws
 * the adaptive rule starting at 100 units, doubling until the minor clears
 * the floor. Every final pitch must be finite and at or above the floor to
 * be returned, each tested independently: a finite extreme `amplitudeScale`
 * can leave `pxPerUnit` finite while any pitch product, the adaptive
 * starting 100-unit minor included, overflows past the largest finite
 * double, and such a pitch is null, the same documented no-line disposition
 * as the nonfinite-pxPerUnit guard, never an Infinity handed to the canvas
 * grid loops. A finite positive `pxPerUnit` does not by itself guarantee a
 * representable product. The adaptive ladder doubles the resulting PIXEL
 * pitch rather than an abstract unit-step accumulator, because the unit
 * step can overflow to Infinity before any pixel pitch can, while the pixel
 * pitch stays exact through every doubling: multiplying by two never rounds,
 * it only overflows, so the ladder runs until the pitch clears the floor or
 * ceases to be representable, with no arbitrary iteration or zoom cap. The
 * major is five minors and is finite-checked like every other pitch. A null
 * spacing means the draw lays no line at that pitch.
 *
 * The optional `out` is the caller-owned output storage of the draw
 * clarification. When it is supplied the same object is reset and written on
 * EVERY return path, the two guard refusals and the overflow refusal
 * included, and returned by identity. When it is absent the original fresh
 * object API is preserved. The arithmetic is one shared body over local
 * scalars, and the result object is constructed only on the fresh path,
 * never when storage is provided.
 */
export function paperGridPx(
  laneHeightPx: number,
  groupRange: number,
  unit: string,
  amplitudeScale: number,
  out?: WaveformGridPx,
): WaveformGridPx {
  let minorPx: number | null = null;
  let majorPx: number | null = null;
  const pxPerUnit = (laneHeightPx / (groupRange * LANE_FACTOR)) * amplitudeScale;
  if (Number.isFinite(pxPerUnit) && pxPerUnit > 0) {
    if (unit === "uV") {
      const rawMinor = VOLTAGE_MINOR_UV * pxPerUnit;
      const rawMajor = VOLTAGE_MAJOR_UV * pxPerUnit;
      minorPx = Number.isFinite(rawMinor) && rawMinor >= GRID_FLOOR_PX ? rawMinor : null;
      majorPx = Number.isFinite(rawMajor) && rawMajor >= GRID_FLOOR_PX ? rawMajor : null;
    } else {
      // The starting 100-unit minor in pixels, finite-checked before the
      // loop: a finite positive pxPerUnit can still overflow this product,
      // and an Infinity minor would skip the doubling loop entirely, since
      // Infinity is not below the floor. Then double the pixel pitch, exact
      // through every doubling until overflow.
      const startingPx = ADAPTIVE_STEP_UNITS * pxPerUnit;
      if (Number.isFinite(startingPx) && startingPx > 0) {
        let steppedPx = startingPx;
        let overflowed = false;
        while (steppedPx < GRID_FLOOR_PX) {
          steppedPx *= 2;
          if (!Number.isFinite(steppedPx)) {
            overflowed = true;
            break;
          }
        }
        if (!overflowed) {
          minorPx = steppedPx;
          const rawMajor = 5 * steppedPx;
          majorPx = Number.isFinite(rawMajor) ? rawMajor : null;
        }
      }
    }
  }
  return emitGridPx(out, minorPx, majorPx);
}

/** The time grid's minor and major pitch, seconds, item 8 and SM4. */
const TIME_MINOR_SECONDS = 0.04;
const TIME_MAJOR_SECONDS = 0.2;

/**
 * The one viewport-wide time grid spacings, item 8: 0.04 s minor and 0.2 s
 * major at `deviceWidthPx / timeSpanSeconds` pixels per second, on the same
 * 8 device pixel floor, each pitch tested independently. A null spacing
 * means no line at that pitch, and when the 0.2 s majors fall under the
 * floor no time grid draws at all. The draw places the lines at absolute
 * multiples of the record's time origin, recomputed on every timeSpan zoom.
 *
 * The optional `out` is the caller-owned output storage of the draw
 * clarification, the same `WaveformGridPx` shape `paperGridPx` accepts.
 * When it is supplied the same object is reset and written on every return
 * path, the nonfinite-pixels-per-second guard included, and returned by
 * identity. When it is absent the original fresh object API is preserved.
 */
export function timeGridPx(
  deviceWidthPx: number,
  timeSpanSeconds: number,
  out?: WaveformGridPx,
): WaveformGridPx {
  let minorPx: number | null = null;
  let majorPx: number | null = null;
  const pxPerSecond = deviceWidthPx / timeSpanSeconds;
  if (Number.isFinite(pxPerSecond) && pxPerSecond > 0) {
    const rawMinor = TIME_MINOR_SECONDS * pxPerSecond;
    const rawMajor = TIME_MAJOR_SECONDS * pxPerSecond;
    minorPx = rawMinor >= GRID_FLOOR_PX ? rawMinor : null;
    majorPx = rawMajor >= GRID_FLOOR_PX ? rawMajor : null;
  }
  return emitGridPx(out, minorPx, majorPx);
}

/** The page and worker use the same concrete Canvas2D surface. */
type WaveformContext = CanvasRenderingContext2D | OffscreenCanvasRenderingContext2D;

/** One prepared lane, in original header order. Samples remain borrowed. */
interface PreparedWaveformLane {
  readonly group: number;
  readonly factor: number;
  readonly offset: number;
  readonly minimum: number;
  readonly maximum: number;
  readonly ownMinimum: number;
  readonly label: string;
  labelWidth: number;
  top: number;
  readonly grid: PreparedWaveformGridPlan;
  baseline: number;
  basePxPerUnit: number;
  relativeOffset: number;
  firstIndex: number;
  lastIndex: number;
  insideFirst: number;
  insideEnd: number;
  decimate: boolean;
  previousVertex: number;
}
interface PreparedWaveformGroup {
  readonly unit: string;
  minimum: number;
  maximum: number;
  range: number;
  readonly grid: WaveformGridPx;
}
interface PreparedWaveform {
  readonly samples: Float32Array;
  readonly sampleCount: number;
  readonly frequency: number;
  readonly lanes: PreparedWaveformLane[];
  readonly groups: PreparedWaveformGroup[];
  readonly column: [number, number];
  readonly timeGrid: WaveformGridPx;
  readonly timePlan: PreparedWaveformGridPlan;
  readonly emptyDash: number[];
  // Successful preflight's captured paint inputs. Geometry remains in the
  // existing lane/grid scratch, and each draw always replans it completely.
  drawVisible: boolean[];
  drawShowGrid: boolean | undefined;
  drawLineWidth: number | undefined;
  drawXFactor: number;
  drawLaneHeight: number;
  drawAmplitudeScale: number;
}

// An installed context alone cannot retain a replaced header or sample buffer.
// Both keys are weak. No global last-record reference exists.
const preparedWaveforms = new WeakMap<WaveformHeader, WeakMap<WaveformContext, PreparedWaveform>>();
const WAVEFORM_FONT = "14px monospace";

/**
 * Prepare one immutable installed record outside redraw. This bounded slice
 * prepares labels/metrics and reusable grid/column storage for the draw.
 */
export function prepareWaveform(
  ctx: WaveformContext,
  samples: Float32Array,
  header: WaveformHeader,
): void {
  let record: WaveformHeader;
  try {
    if (!(samples instanceof Float32Array) || !isPlainObject(header) ||
        !Array.isArray(header.channels) || header.channels.length > HEADER_MAX_BYTES) {
      refuse("waveform-record", "the preparation inputs do not describe a bounded waveform");
    }
    // Every valid record's channel count and total string content fit its
    // bounded header region. These necessary bounds also bound manual inputs
    // before the schema validator allocates its channel snapshot.
    let textLength = typeof header.multiplexGroupLabel === "string" ? header.multiplexGroupLabel.length : 0;
    for (const channel of header.channels) {
      if (!isPlainObject(channel) || typeof channel.label !== "string" || typeof channel.unit !== "string" ||
          (channel.status !== null && typeof channel.status !== "string")) {
        refuse("waveform-record", "a preparation channel does not match the waveform schema");
      }
      textLength += channel.label.length + channel.unit.length + (channel.status === null ? 0 : channel.status.length);
      if (textLength > HEADER_MAX_BYTES) refuse("waveform-record", "the preparation text exceeds the waveform header bound");
    }
    record = headerObject(header);
    const interval = 1 / record.samplingFrequency;
    if (!Number.isFinite(interval) || interval <= 0 || !Number.isFinite(record.samples / record.samplingFrequency) ||
        record.samples / record.samplingFrequency <= 0 || samples.length !== record.samples * record.channels.length) {
      refuse("waveform-record", "the preparation counts or time axis are unusable");
    }
    for (const channel of record.channels) {
      if (!Number.isFinite(channel.timeOffsetSeconds) ||
          !Number.isFinite(channel.timeOffsetSeconds + (record.samples - 1) / record.samplingFrequency)) {
        refuse("waveform-record", "a preparation channel time axis is unusable");
      }
    }
    for (const value of samples) {
      if (!Number.isFinite(value) && !(Number.isNaN(value) && record.paddingValue !== null)) {
        refuse("waveform-record", "a preparation sample is neither finite nor declared padding");
      }
    }
  } catch {
    refuse("waveform-record", "the preparation inputs do not describe a usable waveform");
  }

  const groups: PreparedWaveformGroup[] = [];
  const lanes: PreparedWaveformLane[] = [];
  const groupIndexes = new Map<string, number>();
  for (let index = 0; index < record.channels.length; index += 1) {
    const channel = record.channels[index]!;
    const ownUnit = readoutUnit(channel);
    const unit = ownUnit === "mV" || ownUnit === "V" ? "uV" : ownUnit;
    const factor = ownUnit === "mV" ? 1000 : ownUnit === "V" ? 1_000_000 : 1;
    let groupIndex = groupIndexes.get(unit);
    if (groupIndex === undefined) {
      groupIndex = groups.length;
      groupIndexes.set(unit, groupIndex);
      groups.push({ unit, minimum: 0, maximum: 0, range: 0, grid: { minorPx: null, majorPx: null } });
    }
    // Zero-inclusive but UNEXPANDED lane extrema enter the group union.
    let minimum = 0, maximum = 0;
    const start = index * record.samples;
    for (let sample = 0; sample < record.samples; sample += 1) {
      const value = samples[start + sample]! * factor;
      if (Number.isFinite(value)) { minimum = Math.min(minimum, value); maximum = Math.max(maximum, value); }
    }
    const group = groups[groupIndex]!;
    group.minimum = Math.min(group.minimum, minimum);
    group.maximum = Math.max(group.maximum, maximum);
    const status = channel.status;
    const labelledStatus = status !== null && (status.includes("INVALID") || status.includes("DISCONNECTED") || status.includes("UNCALIBRATED"));
    const label = channel.label + (ownUnit === "" ? "" : " (" + ownUnit + ")") + (labelledStatus ? " (" + status + ")" : "");
    lanes.push({ group: groupIndex, factor, offset: channel.timeOffsetSeconds, minimum, maximum,
      ownMinimum: minimum === maximum ? -1 : minimum, label, labelWidth: 0,
      top: 0, grid: { minorFirst: 0, majorFirst: 0, minorCount: 0, majorCount: 0, minorClass: 0 },
      baseline: 0, basePxPerUnit: 0, relativeOffset: 0, firstIndex: 0, lastIndex: -1,
      insideFirst: 0, insideEnd: 0, decimate: false, previousVertex: -1 });
  }
  for (const group of groups) {
    group.range = group.minimum === group.maximum ? 2 : Math.max(1, group.maximum - group.minimum);
  }
  const prepared: PreparedWaveform = { samples, sampleCount: record.samples, frequency: record.samplingFrequency,
    lanes, groups, column: [-1, -1], timeGrid: { minorPx: null, majorPx: null },
    timePlan: { minorFirst: 0, majorFirst: 0, minorCount: 0, majorCount: 0, minorClass: 0 }, emptyDash: [],
    drawVisible: [], drawShowGrid: undefined, drawLineWidth: undefined,
    drawXFactor: 0, drawLaneHeight: 0, drawAmplitudeScale: 1 };
  let contexts = preparedWaveforms.get(header);
  if (contexts === undefined) { contexts = new WeakMap(); preparedWaveforms.set(header, contexts); }
  contexts.delete(ctx);
  ctx.save();
  try {
    ctx.font = WAVEFORM_FONT;
    for (let index = 0; index < lanes.length; index += 1) {
      const lane = lanes[index]!;
      const width = ctx.measureText(lane.label).width;
      if (!Number.isFinite(width) || width < 0) refuse("waveform-record", "a prepared label metric is unusable");
      // Setup owns this write, and drawing reads the completed immutable metric.
      lane.labelWidth = width;
    }
  } catch {
    refuse("waveform-record", "the preparation context could not measure usable waveform labels");
  } finally { ctx.restore(); }
  contexts.set(ctx, prepared);
}

/** Reused first-position and finite-count planning for one grid. */
interface PreparedWaveformGridPlan {
  minorFirst: number;
  majorFirst: number;
  minorCount: number;
  majorCount: number;
  minorClass: number;
}

/** A bounded remainder avoids an absolute tick index at a huge pan. */
function waveformGridRemainder(value: number, period: number): number {
  const remainder = value % period;
  const positive = remainder < 0 ? remainder + period : remainder;
  return positive === 0 ? 0 : positive;
}

/** Plan relative indexes once, before any paint. No absolute index increments. */
function planWaveformGrid(
  plan: PreparedWaveformGridPlan,
  pitches: WaveformGridPx,
  minorFirst: number,
  majorFirst: number,
  minorClass: number,
  extent: number,
): boolean {
  const minor = pitches.minorPx, major = pitches.majorPx;
  plan.minorFirst = minorFirst; plan.majorFirst = majorFirst;
  plan.minorClass = minorClass;
  plan.minorCount = minor === null || minorFirst > extent ? 0 : Math.floor((extent - minorFirst) / minor) + 1;
  plan.majorCount = major === null || majorFirst > extent ? 0 : Math.floor((extent - majorFirst) / major) + 1;
  if (!Number.isFinite(minorFirst) || minorFirst < 0 || !Number.isFinite(majorFirst) || majorFirst < 0 ||
      !Number.isSafeInteger(plan.minorCount) || plan.minorCount < 0 || !Number.isSafeInteger(plan.majorCount) || plan.majorCount < 0) return false;
  return (minor === null || plan.minorCount === 0 || Number.isFinite(minorFirst + (plan.minorCount - 1) * minor)) &&
    (major === null || plan.majorCount === 0 || Number.isFinite(majorFirst + (plan.majorCount - 1) * major));
}

/** Paint one grid colour from preflighted relative positions and storage. */
function paintWaveformGrid(
  ctx: WaveformContext,
  prepared: PreparedWaveform,
  visible: boolean[],
  deviceWidth: number,
  deviceHeight: number,
  laneHeight: number,
  major: boolean,
): void {
  ctx.strokeStyle = major ? "#7f0000" : "#3f0000";
  ctx.lineWidth = 1;
  ctx.beginPath();
  let painted = false;
  for (let laneIndex = 0; laneIndex < prepared.lanes.length; laneIndex += 1) {
    if (!visible[laneIndex]) continue;
    const lane = prepared.lanes[laneIndex]!, pitches = prepared.groups[lane.group]!.grid, plan = lane.grid;
    const pitch = major ? pitches.majorPx : pitches.minorPx;
    if (pitch === null) continue;
    const first = major ? plan.majorFirst : plan.minorFirst, count = major ? plan.majorCount : plan.minorCount;
    for (let index = 0; index < count; index += 1) {
      if (!major && plan.minorClass >= 0 && (plan.minorClass + index % 5) % 5 === 0) continue;
      const relative = first + index * pitch;
      if (relative > laneHeight) continue;
      const y = lane.top + relative;
      ctx.moveTo(0, y); ctx.lineTo(deviceWidth, y); painted = true;
    }
  }
  const pitch = major ? prepared.timeGrid.majorPx : prepared.timeGrid.minorPx, plan = prepared.timePlan;
  if (pitch !== null) {
    const first = major ? plan.majorFirst : plan.minorFirst, count = major ? plan.majorCount : plan.minorCount;
    for (let index = 0; index < count; index += 1) {
      if (!major && plan.minorClass >= 0 && (plan.minorClass + index % 5) % 5 === 0) continue;
      const x = first + index * pitch;
      if (x > deviceWidth) continue;
      ctx.moveTo(x, 0); ctx.lineTo(x, deviceHeight); painted = true;
    }
  }
  if (painted) ctx.stroke();
}

/** Emit one selected original sample, preserving gaps without extra vertices. */
function strokeWaveformSample(
  ctx: WaveformContext,
  samples: Float32Array,
  lane: PreparedWaveformLane,
  selected: number,
  channelStart: number,
  frequency: number,
  xFactor: number,
  amplitudeScale: number,
): void {
  const value = samples[selected]!;
  if (Number.isNaN(value)) { lane.previousVertex = -1; return; }
  let connected = lane.previousVertex >= 0;
  // Intervals between emitted indices are disjoint. Scan the ORIGINAL
  // sequence, including omitted columns and the outside-neighbor intervals.
  for (let index = lane.previousVertex + 1; connected && index < selected; index += 1) {
    if (Number.isNaN(samples[index])) connected = false;
  }
  const x = (lane.relativeOffset + (selected - channelStart) / frequency) * xFactor;
  const y = lane.baseline - value * lane.factor * lane.basePxPerUnit * amplitudeScale;
  if (connected) ctx.lineTo(x, y); else ctx.moveTo(x, y);
  lane.previousVertex = selected;
}

/**
 * Plan the prepared waveform's complete drawing geometry without calling or
 * writing the context. Structural mismatches throw WaveformRecordError.
 * Numeric admission returns false with no context touch. Existing prepared
 * scratch may change, so a later draw always runs this full preflight again.
 * Success does not promise that subsequent context operations cannot throw.
 */
export function preflightWaveform(
  ctx: WaveformContext,
  samples: Float32Array,
  header: WaveformHeader,
  view: WaveformView,
  deviceWidth: number,
  deviceHeight: number,
): boolean {
  const prepared = preparedWaveforms.get(header)?.get(ctx);
  if (prepared === undefined || prepared.samples !== samples || samples.length !== prepared.sampleCount * prepared.lanes.length) {
    refuse("waveform-record", "the waveform record and context have no matching preparation");
  }
  if (view === null || typeof view !== "object") return false;
  const start = view.timeStart, span = view.timeSpan, scale = view.amplitudeScale, offset = view.amplitudeOffset;
  const visible = view.visible, showGrid = view.showGrid, width = view.lineWidth;
  if (!Number.isFinite(start) || !Number.isFinite(span) || span <= 0 || !Number.isFinite(scale) || scale <= 0 ||
      !Number.isFinite(offset) || !Number.isFinite(deviceWidth) || deviceWidth <= 0 || !Number.isFinite(deviceHeight) || deviceHeight <= 0 ||
      !Array.isArray(visible) || visible.length !== prepared.lanes.length ||
      (showGrid !== undefined && typeof showGrid !== "boolean") ||
      (width !== undefined && (!Number.isFinite(width) || width <= 0))) return false;
  let count = 0;
  for (let index = 0; index < visible.length; index += 1) {
    if (typeof visible[index] !== "boolean") return false;
    if (visible[index]) count += 1;
  }
  const xFactor = deviceWidth / span;
  if (count > 0 && !Number.isFinite(xFactor)) return false;
  const laneHeight = count === 0 ? 0 : deviceHeight / count;
  // Preflight all visible geometry BEFORE any canvas operation. Endpoints and
  // extrema bound the affine mappings, including the two crossing neighbors.
  if (count > 0) {
    let ordinal = 0;
    for (let index = 0; index < prepared.lanes.length; index += 1) {
      if (!visible[index]) continue;
      const lane = prepared.lanes[index]!, group = prepared.groups[lane.group]!;
      const base = laneHeight / (group.range * LANE_FACTOR);
      const baseline = (ordinal + 1) * laneHeight + lane.ownMinimum * base - offset;
      if (!Number.isFinite(base) || !Number.isFinite(baseline) ||
          !Number.isFinite(baseline - lane.minimum * base * scale) || !Number.isFinite(baseline - lane.maximum * base * scale)) return false;
      lane.top = ordinal * laneHeight;
      lane.baseline = baseline; lane.basePxPerUnit = base;
      lane.relativeOffset = lane.offset - start;
      const lastTime = lane.relativeOffset + (prepared.sampleCount - 1) / prepared.frequency;
      lane.firstIndex = 0; lane.lastIndex = prepared.sampleCount - 1;
      if (lane.relativeOffset > span || lastTime < 0) {
        lane.lastIndex = -1;
      } else {
        if (lane.relativeOffset < 0) lane.firstIndex = Math.max(0, Math.floor(-lane.relativeOffset * prepared.frequency));
        if (lastTime > span) lane.lastIndex = Math.min(lane.lastIndex, Math.ceil((span - lane.relativeOffset) * prepared.frequency));
        const firstX = (lane.relativeOffset + lane.firstIndex / prepared.frequency) * xFactor;
        const lastX = (lane.relativeOffset + lane.lastIndex / prepared.frequency) * xFactor;
        if (!Number.isFinite(firstX) || !Number.isFinite(lastX)) return false;
      }
      lane.insideFirst = lane.firstIndex; lane.insideEnd = lane.lastIndex + 1;
      if (lane.lastIndex >= lane.firstIndex) {
        // Bounds are on actual sample-centre coordinates, including padding
        // slots, not on the two neighbors retained for canvas clipping.
        let low = lane.firstIndex, high = lane.lastIndex + 1;
        while (low < high) {
          const middle = Math.floor((low + high) / 2);
          const x = (lane.relativeOffset + middle / prepared.frequency) * xFactor;
          if (x < 0) low = middle + 1; else high = middle;
        }
        lane.insideFirst = low; high = lane.lastIndex + 1;
        while (low < high) {
          const middle = Math.floor((low + high) / 2);
          const x = (lane.relativeOffset + middle / prepared.frequency) * xFactor;
          if (x < deviceWidth) low = middle + 1; else high = middle;
        }
        lane.insideEnd = low;
      }
      lane.decimate = lane.insideEnd - lane.insideFirst > 2 * deviceWidth;
      ordinal += 1;
    }
  }
  if (showGrid !== false) {
    timeGridPx(deviceWidth, span, prepared.timeGrid);
    const fraction = start - Math.floor(start);
    let firstMinorTick = Math.ceil(fraction * 25), firstMajorTick = Math.ceil(fraction * 5);
    // A rounded product can land exactly on an integer just below the
    // represented fraction. Advance that bounded tick, never use a tolerance.
    if (firstMinorTick / 25 < fraction) firstMinorTick += 1;
    if (firstMajorTick / 5 < fraction) firstMajorTick += 1;
    const minorFirst = prepared.timeGrid.minorPx === null ? 0 : (firstMinorTick / 25 - fraction) * xFactor;
    const majorFirst = prepared.timeGrid.majorPx === null ? 0 : (firstMajorTick / 5 - fraction) * xFactor;
    if (!planWaveformGrid(prepared.timePlan, prepared.timeGrid, minorFirst, majorFirst, firstMinorTick % 5, deviceWidth)) return false;
    if (count > 0) {
      for (let index = 0; index < prepared.groups.length; index += 1) {
        const group = prepared.groups[index]!;
        paperGridPx(laneHeight, group.range, group.unit, scale, group.grid);
      }
      for (let index = 0; index < prepared.lanes.length; index += 1) {
        if (!visible[index]) continue;
        const lane = prepared.lanes[index]!, pitches = prepared.groups[lane.group]!.grid;
        let firstMajor = 0, firstMinor = 0, minorClass = -1;
        if (pitches.majorPx !== null) {
          const period = pitches.majorPx;
          firstMajor = waveformGridRemainder(waveformGridRemainder(lane.baseline, period) - waveformGridRemainder(lane.top, period), period);
          if (pitches.minorPx !== null) {
            firstMinor = waveformGridRemainder(firstMajor, pitches.minorPx);
            const steps = Math.round((firstMajor - firstMinor) / pitches.minorPx);
            minorClass = (5 - steps % 5) % 5;
          }
        } else if (pitches.minorPx !== null) {
          const period = pitches.minorPx;
          firstMinor = waveformGridRemainder(waveformGridRemainder(lane.baseline, period) - waveformGridRemainder(lane.top, period), period);
        }
        if (!planWaveformGrid(lane.grid, pitches, firstMinor, firstMajor, minorClass, laneHeight)) return false;
        if (pitches.minorPx !== null && lane.grid.minorCount > 0 &&
            !Number.isFinite(lane.top + firstMinor + (lane.grid.minorCount - 1) * pitches.minorPx)) return false;
        if (pitches.majorPx !== null && lane.grid.majorCount > 0 &&
            !Number.isFinite(lane.top + firstMajor + (lane.grid.majorCount - 1) * pitches.majorPx)) return false;
      }
    }
  }
  prepared.drawVisible = visible;
  prepared.drawShowGrid = showGrid;
  prepared.drawLineWidth = width;
  prepared.drawXFactor = xFactor;
  prepared.drawLaneHeight = laneHeight;
  prepared.drawAmplitudeScale = scale;
  return true;
}

/**
 * Background, grid, baseline, trace and prepared-label draw. Dense windows
 * select at most two original extrema per half-open device column, plus
 * separate crossing neighbors. Other windows retain full resolution. No
 * lazy preparation, sample copy, application allocation, text measurement
 * or per-lane trace clip. Returns false for a no-touch preflight refusal,
 * true after completed drawing and context restoration. Provider/context
 * failures still throw.
 */
export function drawWaveform(
  ctx: WaveformContext,
  samples: Float32Array,
  header: WaveformHeader,
  view: WaveformView,
  deviceWidth: number,
  deviceHeight: number,
): boolean {
  // Keep the exact preparation used by preflight, even if a caller's view
  // getter installs another preparation. The synchronous preflight either
  // throws for a mismatch or plans this reference before painting. No paint
  // scalar is read twice.
  const preparation = preparedWaveforms.get(header)?.get(ctx);
  if (!preflightWaveform(ctx, samples, header, view, deviceWidth, deviceHeight)) return false;
  const prepared = preparation!;
  const { drawVisible: visible, drawShowGrid: showGrid, drawLineWidth: width,
    drawXFactor: xFactor, drawLaneHeight: laneHeight, drawAmplitudeScale: scale } = prepared;
  ctx.save();
  try {
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.globalAlpha = 1;
    ctx.globalCompositeOperation = "source-over";
    ctx.filter = "none";
    ctx.shadowBlur = 0; ctx.shadowOffsetX = 0; ctx.shadowOffsetY = 0;
    ctx.shadowColor = "rgba(0,0,0,0)";
    ctx.setLineDash(prepared.emptyDash); ctx.lineDashOffset = 0;
    ctx.lineCap = "butt"; ctx.lineJoin = "miter"; ctx.miterLimit = 10;
    ctx.font = WAVEFORM_FONT;
    ctx.fillStyle = "#000000";
    ctx.fillRect(0, 0, deviceWidth, deviceHeight);
    if (showGrid !== false) {
      paintWaveformGrid(ctx, prepared, visible, deviceWidth, deviceHeight, laneHeight, false);
      paintWaveformGrid(ctx, prepared, visible, deviceWidth, deviceHeight, laneHeight, true);
    }
    for (let index = 0; index < prepared.lanes.length; index += 1) {
      if (!visible[index]) continue;
      const lane = prepared.lanes[index]!;
      ctx.strokeStyle = "#7f4c00"; ctx.lineWidth = 2;
      ctx.beginPath(); ctx.moveTo(0, lane.baseline); ctx.lineTo(deviceWidth, lane.baseline); ctx.stroke();
      ctx.strokeStyle = "#ffffff"; ctx.lineWidth = width === undefined ? 1 : width;
      ctx.beginPath();
      lane.previousVertex = -1;
      const channelStart = index * prepared.sampleCount;
      if (!lane.decimate) {
        // Retain the accepted full-resolution path, including count-zero
        // crossing segments and exact-threshold records.
        for (let sample = lane.firstIndex; sample <= lane.lastIndex; sample += 1) {
          strokeWaveformSample(ctx, samples, lane, channelStart + sample, channelStart, prepared.frequency, xFactor, scale);
        }
      } else {
        if (lane.insideFirst > lane.firstIndex) {
          strokeWaveformSample(ctx, samples, lane, channelStart + lane.insideFirst - 1, channelStart, prepared.frequency, xFactor, scale);
        }
        let cursor = lane.insideFirst;
        // Decimation implies ceil(width) <= ceil(visibleCount/2), bounded
        // by the accepted sample total. No arbitrary column or width cap.
        for (let column = 0; column < Math.ceil(deviceWidth); column += 1) {
          const right = Math.min(column + 1, deviceWidth);
          let end = cursor;
          while (end < lane.insideEnd && (lane.relativeOffset + end / prepared.frequency) * xFactor < right) end += 1;
          columnExtremes(samples, channelStart + cursor, channelStart + end, prepared.column);
          const minimum = prepared.column[0], maximum = prepared.column[1];
          if (minimum >= 0) {
            const first = Math.min(minimum, maximum), second = Math.max(minimum, maximum);
            strokeWaveformSample(ctx, samples, lane, first, channelStart, prepared.frequency, xFactor, scale);
            if (second !== first) strokeWaveformSample(ctx, samples, lane, second, channelStart, prepared.frequency, xFactor, scale);
          }
          cursor = end;
        }
        if (lane.insideEnd <= lane.lastIndex) {
          strokeWaveformSample(ctx, samples, lane, channelStart + lane.insideEnd, channelStart, prepared.frequency, xFactor, scale);
        }
      }
      ctx.stroke();
    }
    ctx.textAlign = "left"; ctx.textBaseline = "alphabetic";
    for (let index = 0; index < prepared.lanes.length; index += 1) {
      if (!visible[index]) continue;
      const lane = prepared.lanes[index]!;
      // Pinned ECGUtilities.js206–217 in device space. Canvas bounds clip
      // tiny surfaces naturally, with no size-dependent font or inset rule.
      ctx.fillStyle = "#000000";
      ctx.fillRect(5, lane.top, lane.labelWidth + 4, 18);
      ctx.fillStyle = "#ffff00";
      ctx.fillText(lane.label, 5, lane.top + 14);
    }
  } finally { ctx.restore(); }
  return true;
}

/** One raw device-pixel point, no half-pixel centre, per AC19's round 5 N2. */
interface WaveformPoint {
  readonly x: number;
  readonly y: number;
}

/** A usable view for the readout mapping: finite start, finite positive span. */
function usableView(view: WaveformView): boolean {
  return (
    Number.isFinite(view.timeStart) &&
    Number.isFinite(view.timeSpan) &&
    view.timeSpan > 0
  );
}

/**
 * The header channel owning the display lane at device y, the readout
 * interface clarification: visible channels compact in header order into
 * equal-height lanes, intervals half-open so an exact internal boundary
 * selects the next visible lane, and y at deviceHeight or outside selects
 * none. The returned index is the ORIGINAL header index, never the compact
 * lane ordinal, and a hidden lane cannot be selected through its old
 * geometric position because it compacts away.
 */
function laneChannel(
  view: WaveformView,
  header: WaveformHeader,
  y: number,
  deviceHeight: number,
): number | null {
  if (!Number.isFinite(y) || !Number.isFinite(deviceHeight) || deviceHeight <= 0) {
    return null;
  }
  if (y < 0 || y >= deviceHeight) {
    return null;
  }
  let visibleCount = 0;
  for (let index = 0; index < header.channels.length; index += 1) {
    if (view.visible[index] === true) {
      visibleCount += 1;
    }
  }
  if (visibleCount === 0) {
    return null;
  }
  // Half-open: floor places an exact internal boundary in the next lane.
  // Clamped only against rounding at the extreme bottom of the last lane,
  // y being already strictly inside [0, deviceHeight).
  const lane = Math.min(Math.floor((y / deviceHeight) * visibleCount), visibleCount - 1);
  let seen = 0;
  for (let index = 0; index < header.channels.length; index += 1) {
    if (view.visible[index] === true) {
      if (seen === lane) {
        return index;
      }
      seen += 1;
    }
  }
  return null;
}

/**
 * The snapped sample index for one point's x in one channel, the approved
 * equation rearranged into the stable relative form of the readout
 * clarification: round(((timeStart - channelOffset) + (x / deviceWidth) *
 * timeSpan) * fs), then clamp to 0 .. samples - 1. The channel offset is
 * subtracted from the view start BEFORE the fraction is added, so a large
 * common offset cancels exactly instead of swallowing a small increment,
 * which is what preserves sample 1 when view start and offset are both 2^53.
 * A finite out-of-range x clamps the sample index, never a canvas position.
 * A nonfinite coordinate, a bad width or an unusable numerical mapping
 * returns null.
 */
function snappedIndex(
  header: WaveformHeader,
  channelIndex: number,
  view: WaveformView,
  x: number,
  deviceWidth: number,
): number | null {
  if (!Number.isFinite(x) || !Number.isFinite(deviceWidth) || deviceWidth <= 0) {
    return null;
  }
  const channel = header.channels[channelIndex];
  if (channel === undefined) {
    return null;
  }
  const scaled =
    ((view.timeStart - channel.timeOffsetSeconds) + (x / deviceWidth) * view.timeSpan) *
    header.samplingFrequency;
  if (!Number.isFinite(scaled)) {
    return null;
  }
  return Math.max(0, Math.min(Math.round(scaled), header.samples - 1));
}

/** The readout unit: the channel's own code, empty for raw or UNCALIBRATED. */
function readoutUnit(channel: WaveformChannel): string {
  if (channel.unit === "" || (channel.status ?? "").includes("UNCALIBRATED")) {
    return "";
  }
  return channel.unit;
}

/**
 * The pointer readout snapped to the signal, AC19 and D2, at the approved
 * seven-argument signature with separate raw numeric device x and y, no
 * half-pixel centre. The device y selects its visible lane, the lane's
 * header channel supplies the offset, unit and channel-major sample
 * `channel * samples + index`, and the result carries the channel's ORIGINAL
 * header index, the sample's absolute time `channelOffset + index / fs` in
 * representable seconds, the calibrated value exactly as the record holds
 * it and the unit: the channel's own UCUM code, or the empty string for a
 * raw or UNCALIBRATED channel, per the lead unit rule. No draw-group
 * conversion and no second calibration happens here. A padding NaN sample
 * names no sample and returns null, as do a nonfinite coordinate, a lane
 * outside [0, deviceHeight), no visible lane, invalid dimensions and an
 * unusable view. No sample buffer is copied.
 */
export function readWaveformPoint(
  samples: Float32Array,
  header: WaveformHeader,
  view: WaveformView,
  x: number,
  y: number,
  deviceWidth: number,
  deviceHeight: number,
): { channel: number; timeSeconds: number; value: number; unit: string } | null {
  if (!usableView(view)) {
    return null;
  }
  if (!Number.isFinite(x) || !Number.isFinite(y)) {
    return null;
  }
  const channelIndex = laneChannel(view, header, y, deviceHeight);
  if (channelIndex === null) {
    return null;
  }
  const index = snappedIndex(header, channelIndex, view, x, deviceWidth);
  if (index === null) {
    return null;
  }
  const value = samples[channelIndex * header.samples + index];
  if (value === undefined || Number.isNaN(value)) {
    return null;
  }
  const channel = header.channels[channelIndex];
  if (channel === undefined) {
    return null;
  }
  return {
    channel: channelIndex,
    timeSeconds: channel.timeOffsetSeconds + index / header.samplingFrequency,
    value,
    unit: readoutUnit(channel),
  };
}

/**
 * The two-point caliper, AC17 and the start-lane rule of the readout
 * clarification. The endpoints are readonly point objects, the only
 * object-form coordinates in the readout API. The lane where the drag
 * STARTED owns the caliper: the channel is selected once from p0's y, both
 * endpoints snap in THAT channel, and p1.y is required finite but never
 * selects a lane, so values from two channels or two units are never
 * subtracted even when the drag ends over another lane or outside the
 * canvas. Deltas are absolute, per cornerstone's per-axis differences:
 * elapsed time is `abs(index1 - index0) / fs`, formed from the index
 * difference so a large common offset cannot cancel it even where the two
 * absolute timestamps round to the same double, and the value delta is
 * `abs(v1 - v0)` of the same channel's samples. The unit is the owning
 * channel's, empty for raw or UNCALIBRATED. A padding NaN at either
 * endpoint returns null, as do nonfinite coordinates, a bad dimension, no
 * visible start lane and an unusable view. No sample buffer is copied.
 */
export function caliperReadout(
  samples: Float32Array,
  header: WaveformHeader,
  view: WaveformView,
  p0: WaveformPoint,
  p1: WaveformPoint,
  deviceWidth: number,
  deviceHeight: number,
): { channel: number; deltaSeconds: number; deltaValue: number; unit: string } | null {
  if (!usableView(view)) {
    return null;
  }
  if (
    p0 === null ||
    p1 === null ||
    !Number.isFinite(p0.x) ||
    !Number.isFinite(p0.y) ||
    !Number.isFinite(p1.x) ||
    !Number.isFinite(p1.y)
  ) {
    return null;
  }
  const channelIndex = laneChannel(view, header, p0.y, deviceHeight);
  if (channelIndex === null) {
    return null;
  }
  const index0 = snappedIndex(header, channelIndex, view, p0.x, deviceWidth);
  if (index0 === null) {
    return null;
  }
  const index1 = snappedIndex(header, channelIndex, view, p1.x, deviceWidth);
  if (index1 === null) {
    return null;
  }
  const base = channelIndex * header.samples;
  const value0 = samples[base + index0];
  const value1 = samples[base + index1];
  if (value0 === undefined || value1 === undefined || Number.isNaN(value0) || Number.isNaN(value1)) {
    return null;
  }
  const channel = header.channels[channelIndex];
  if (channel === undefined) {
    return null;
  }
  return {
    channel: channelIndex,
    deltaSeconds: Math.abs(index1 - index0) / header.samplingFrequency,
    deltaValue: Math.abs(value1 - value0),
    unit: readoutUnit(channel),
  };
}
