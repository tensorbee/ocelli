/**
 * The decode module's 76-byte facts record, read. F-300.
 *
 * The packaged decode worker copies the record out of linear memory with
 * `exportDecodedFrame` and this file reads the copy, never a view over wasm
 * memory. Every offset and every `window_source` code comes from
 * `facts.generated.ts`, which `crates/ocelli-wasm/tests/facts_typegen.rs`
 * writes from the Rust layout and compares byte for byte, so no offset is
 * restated here.
 *
 * `readFrameFacts` returns null for a record that is not 76 bytes or that
 * fails the folder viewer's validation rules (`decode-worker.js`
 * `parseFactsRecord`), extended to `window_source` codes 0 to 5 with 4
 * refused until F-303. It never throws, the `readViewportState` convention.
 */

import { FACTS_OFFSET, FACTS_RECORD_BYTES, FACTS_WINDOW_SOURCE } from "./facts.generated.js";

/** The record's fixed length, from the Rust layout. */
export const FRAME_FACTS_BYTES: 76 = FACTS_RECORD_BYTES;

export type FrameKind = "monochrome" | "rgb";

/**
 * Which rule formed the frame's stage 2.
 *
 * `file` the frame's own pair, `auto` the automatic LINEAR_EXACT window,
 * `none` no window (a constant frame, and every colour frame), `range` the
 * minimum-to-maximum window over the post-modality samples, `percentile`
 * F-303's window, refused by this reader until F-303, and `voi-lut` the
 * frame's VOI LUT Sequence item, PS3.3 C.11.2.
 */
export type FrameWindowSource = "file" | "auto" | "none" | "range" | "percentile" | "voi-lut";

/** A window the record carries, in the frame's post-modality units. */
export interface FrameWindow {
  readonly center: number;
  readonly width: number;
  readonly fn: "linear" | "linear_exact" | "sigmoid";
  readonly source: "file" | "auto" | "range" | "percentile";
  /** The selected pair's index, null unless `source` is `file`. */
  readonly fileIndex: number | null;
}

export interface FrameFacts {
  readonly kind: FrameKind;
  readonly columns: number;
  readonly rows: number;
  readonly frames: number;
  /** Null for `none` and `voi-lut`. */
  readonly window: FrameWindow | null;
  readonly windowSource: FrameWindowSource;
  readonly monochrome1: boolean;
  readonly icc: "none" | "applied" | "unsupported";
  /** F-247's presentation notice token. */
  readonly presentation: string;
  /** The u64 content id of the frame's encoded bytes. */
  readonly content: bigint;
}

/**
 * The record's fields the packaged workers need beside the public facts.
 * Internal to `@ocelli/core`, not exported from `index.ts`.
 */
export interface FrameFactsRecord {
  readonly facts: FrameFacts;
  readonly sampleLen: number;
  readonly series: bigint;
  readonly parseCount: number;
  /** The record's raw `window_fn` code, 0 to 2. */
  readonly windowFnCode: number;
}

/**
 * F-247. The presentation notice codes `remote.rs` writes to the record's
 * last u32, in code order, as the folder viewer's decode worker maps them.
 */
const PRESENTATION_TOKENS = [
  "none",
  "absent-value",
  "refused-metadata",
  "refused-frame-out-of-range",
  "refused-frame-overlay-unsupported",
  "refused-bits-allocated",
  "refused-polygon",
  "refused-shutter",
  "refused-reader",
  "refused-mask-extent",
] as const;

const WINDOW_FUNCTIONS = ["linear", "linear_exact", "sigmoid"] as const;
const ICC_STATES = ["none", "applied", "unsupported"] as const;
const ICC_KIND_MIN = 1;
const ICC_KIND_MAX = 15;
/** A sample length is a u32, so more pixels than this cannot be named. */
const PIXEL_LIMIT = 0x1_0000_0000;

const SOURCE_NAMES: Readonly<Record<number, FrameWindowSource>> = {
  [FACTS_WINDOW_SOURCE.file]: "file",
  [FACTS_WINDOW_SOURCE.auto]: "auto",
  [FACTS_WINDOW_SOURCE.none]: "none",
  [FACTS_WINDOW_SOURCE.range]: "range",
  [FACTS_WINDOW_SOURCE.percentile]: "percentile",
  [FACTS_WINDOW_SOURCE.voiLut]: "voi-lut",
};

/** Read one copied record, or null when it is not a valid record. Never throws. */
export function readFrameFacts(record: ArrayBuffer | Uint8Array): FrameFacts | null {
  return readFrameFactsRecord(record)?.facts ?? null;
}

/**
 * Read one copied record with the fields the packaged workers need, or null.
 * Never throws.
 */
export function readFrameFactsRecord(record: ArrayBuffer | Uint8Array): FrameFactsRecord | null {
  let view: DataView;
  if (record instanceof ArrayBuffer) {
    view = new DataView(record);
  } else if (record instanceof Uint8Array) {
    view = new DataView(record.buffer, record.byteOffset, record.byteLength);
  } else {
    return null;
  }
  if (view.byteLength !== FRAME_FACTS_BYTES) {
    return null;
  }
  const kindCode = view.getUint32(FACTS_OFFSET.kind, true);
  const columns = view.getUint32(FACTS_OFFSET.columns, true);
  const rows = view.getUint32(FACTS_OFFSET.rows, true);
  const frames = view.getUint32(FACTS_OFFSET.frames, true);
  const sampleLen = view.getUint32(FACTS_OFFSET.sampleLen, true);
  const center = view.getFloat32(FACTS_OFFSET.windowCenter, true);
  const width = view.getFloat32(FACTS_OFFSET.windowWidth, true);
  const windowFnCode = view.getUint32(FACTS_OFFSET.windowFn, true);
  const invert = view.getUint32(FACTS_OFFSET.invert, true);
  const sourceCode = view.getUint32(FACTS_OFFSET.windowSource, true);
  const windowIndex = view.getUint32(FACTS_OFFSET.windowIndex, true);
  const iccCode = view.getUint32(FACTS_OFFSET.icc, true);
  const iccKind = view.getUint32(FACTS_OFFSET.iccKind, true);
  // The two u64 fields are not 8-aligned. A DataView reads them unaligned.
  const content = view.getBigUint64(FACTS_OFFSET.content, true);
  const series = view.getBigUint64(FACTS_OFFSET.series, true);
  const parseCount = view.getUint32(FACTS_OFFSET.parseCount, true);
  const presentationCode = view.getUint32(FACTS_OFFSET.presentation, true);

  if (kindCode !== 0 && kindCode !== 1) return null;
  const pixels = columns * rows;
  const bytesPerSample = kindCode === 0 ? 4 : 12;
  if (
    columns === 0 ||
    rows === 0 ||
    frames === 0 ||
    pixels > PIXEL_LIMIT ||
    sampleLen !== pixels * bytesPerSample ||
    !Number.isFinite(center) ||
    !Number.isFinite(width) ||
    windowFnCode >= WINDOW_FUNCTIONS.length ||
    invert > 1 ||
    iccCode >= ICC_STATES.length ||
    (iccCode === 2 ? iccKind < ICC_KIND_MIN || iccKind > ICC_KIND_MAX : iccKind !== 0) ||
    parseCount === 0 ||
    presentationCode >= PRESENTATION_TOKENS.length
  ) {
    return null;
  }
  const named = SOURCE_NAMES[sourceCode];
  // Code 4 is F-303's percentile window and no build writes it yet.
  if (named === undefined || named === "percentile") {
    return null;
  }
  let windowSource: FrameWindowSource = named;
  let window: FrameWindow | null = null;
  if (kindCode === 1) {
    // Stage 2 does not apply to colour. The record's zero window is the
    // no-window form, never a window.
    windowSource = "none";
  } else if (named === "none" || named === "voi-lut") {
    // Both carry the no-window disposition, centre 0 and width 0.
    if (center !== 0 || width !== 0) return null;
  } else {
    if (!(width > 0)) return null;
    window = {
      center,
      width,
      fn: WINDOW_FUNCTIONS[windowFnCode] ?? "linear",
      source: named,
      fileIndex: named === "file" ? windowIndex : null,
    };
  }
  return {
    facts: {
      kind: kindCode === 0 ? "monochrome" : "rgb",
      columns,
      rows,
      frames,
      window,
      windowSource,
      monochrome1: invert === 1,
      icc: ICC_STATES[iccCode] ?? "none",
      presentation: PRESENTATION_TOKENS[presentationCode] ?? "none",
      content,
    },
    sampleLen,
    series,
    parseCount,
    windowFnCode,
  };
}
