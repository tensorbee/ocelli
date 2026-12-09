/**
 * F-300 AC11 and AC12. The facts record reader.
 *
 * Every record here is built with the F-202 plan's offset table typed in as
 * literals, never with the generated constants the reader uses, so a moved
 * offset in either place turns a row red. The values are the record shapes
 * `remote.rs` writes: AC3's range record is a 4 by 3 monochrome frame whose
 * range window is LINEAR_EXACT, `window_fn` 1, `window_source` 3, PS3.3
 * C.11.2.1.3.2.
 */

import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

import { describe, expect, it } from "vitest";

import { FRAME_FACTS_BYTES, readFrameFacts, readFrameFactsRecord } from "./frame-facts.js";

interface Fields {
  kind: number;
  columns: number;
  rows: number;
  frames: number;
  sampleLen: number;
  center: number;
  width: number;
  fn: number;
  invert: number;
  source: number;
  index: number;
  icc: number;
  iccKind: number;
  content: bigint;
  series: bigint;
  parseCount: number;
  presentation: number;
}

/** A 4 by 3 monochrome frame, 4 bytes per sample, the file's pair 1. */
function base(): Fields {
  return {
    kind: 0,
    columns: 4,
    rows: 3,
    frames: 2,
    sampleLen: 4 * 3 * 4,
    center: 40,
    width: 400,
    fn: 0,
    invert: 0,
    source: 0,
    index: 1,
    icc: 0,
    iccKind: 0,
    content: 0x0102_0304_0506_0708n,
    series: 0x1112_1314_1516_1718n,
    parseCount: 1,
    presentation: 0,
  };
}

/** The F-202 plan's table, little-endian, typed in here. */
function record(fields: Fields, length = 76): ArrayBuffer {
  const buffer = new ArrayBuffer(length);
  if (length < 76) return buffer;
  const view = new DataView(buffer);
  view.setUint32(0, fields.kind, true);
  view.setUint32(4, fields.columns, true);
  view.setUint32(8, fields.rows, true);
  view.setUint32(12, fields.frames, true);
  view.setUint32(16, fields.sampleLen, true);
  view.setFloat32(20, fields.center, true);
  view.setFloat32(24, fields.width, true);
  view.setUint32(28, fields.fn, true);
  view.setUint32(32, fields.invert, true);
  view.setUint32(36, fields.source, true);
  view.setUint32(40, fields.index, true);
  view.setUint32(44, fields.icc, true);
  view.setUint32(48, fields.iccKind, true);
  view.setBigUint64(52, fields.content, true);
  view.setBigUint64(60, fields.series, true);
  view.setUint32(68, fields.parseCount, true);
  view.setUint32(72, fields.presentation, true);
  return buffer;
}

describe("readFrameFacts, AC11", () => {
  it("is 76 bytes", () => {
    expect(FRAME_FACTS_BYTES).toBe(76);
  });

  it("reads every field at its table offset", () => {
    const read = readFrameFactsRecord(
      record({ ...base(), invert: 1, icc: 2, iccKind: 7, presentation: 9, parseCount: 3 }),
    );
    expect(read).not.toBeNull();
    expect(read?.facts).toEqual({
      kind: "monochrome",
      columns: 4,
      rows: 3,
      frames: 2,
      window: { center: 40, width: 400, fn: "linear", source: "file", fileIndex: 1 },
      windowSource: "file",
      monochrome1: true,
      icc: "unsupported",
      presentation: "refused-mask-extent",
      content: 0x0102_0304_0506_0708n,
    });
    expect(read?.sampleLen).toBe(48);
    expect(read?.series).toBe(0x1112_1314_1516_1718n);
    expect(read?.parseCount).toBe(3);
  });

  it("restates no offset by hand", () => {
    // The reader takes every offset from facts.generated.ts. A numeric
    // literal passed to a DataView getter would be a second copy.
    const source = readFileSync(fileURLToPath(new URL("./frame-facts.ts", import.meta.url)), "utf8");
    expect(source).not.toMatch(/get(?:Uint32|Float32|BigUint64)\(\s*\d/);
  });

  it("reads a Uint8Array window of a larger buffer", () => {
    const bytes = new Uint8Array(80);
    bytes.set(new Uint8Array(record(base())), 4);
    expect(readFrameFacts(bytes.subarray(4, 80))?.columns).toBe(4);
  });
});

describe("readFrameFacts, AC12", () => {
  const refused: [string, ArrayBuffer][] = [
    ["75 bytes", record(base(), 75)],
    ["77 bytes", record(base(), 77)],
    ["kind 2", record({ ...base(), kind: 2 })],
    ["columns 0", record({ ...base(), columns: 0, sampleLen: 0 })],
    ["a monochrome sample length of columns * rows * 12", record({ ...base(), sampleLen: 4 * 3 * 12 })],
    ["an RGB sample length of columns * rows * 4", record({ ...base(), kind: 1, sampleLen: 4 * 3 * 4 })],
    ["a non-finite centre", record({ ...base(), center: Number.NaN })],
    ["an infinite width", record({ ...base(), width: Number.POSITIVE_INFINITY })],
    ["code 6", record({ ...base(), source: 6 })],
    ["window function 3", record({ ...base(), fn: 3 })],
    ["parse count 0", record({ ...base(), parseCount: 0 })],
    ["presentation code 10", record({ ...base(), presentation: 10 })],
    ["an ICC kind without the unsupported code", record({ ...base(), icc: 1, iccKind: 3 })],
  ];
  for (const [name, bytes] of refused) {
    it(`returns null for ${name}`, () => {
      expect(() => readFrameFacts(bytes)).not.toThrow();
      expect(readFrameFacts(bytes)).toBeNull();
    });
  }

  it("returns null for a value that is not a buffer", () => {
    expect(readFrameFacts("record" as unknown as ArrayBuffer)).toBeNull();
  });

  it("reads AC3's range record as the range window, LINEAR_EXACT", () => {
    // AC1's range values, width 4095 and centre 1023.5.
    const facts = readFrameFacts(
      record({ ...base(), center: 1023.5, width: 4095, fn: 1, source: 3, index: 0xffff_ffff }),
    );
    expect(facts).toMatchObject({
      windowSource: "range",
      window: { source: "range", fn: "linear_exact", center: 1023.5, width: 4095, fileIndex: null },
    });
  });

  it("reads F-303's code 4 as the percentile window, LINEAR_EXACT", () => {
    // F-303 AC1's window on the route, width 6.5 and centre 3.25.
    const facts = readFrameFacts(
      record({ ...base(), center: 3.25, width: 6.5, fn: 1, source: 4, index: 0xffff_ffff }),
    );
    expect(facts).toMatchObject({
      windowSource: "percentile",
      window: { source: "percentile", fn: "linear_exact", center: 3.25, width: 6.5, fileIndex: null },
    });
  });

  it("returns null for a percentile record with no width", () => {
    expect(readFrameFacts(record({ ...base(), center: 0, width: 0, fn: 1, source: 4 }))).toBeNull();
  });

  it("reads a VOI LUT record as voi-lut with no window", () => {
    const facts = readFrameFacts(
      record({ ...base(), center: 0, width: 0, source: 5, index: 0xffff_ffff }),
    );
    expect(facts?.windowSource).toBe("voi-lut");
    expect(facts?.window).toBeNull();
  });

  it("reads a constant frame's code 2 as none with no window", () => {
    const facts = readFrameFacts(record({ ...base(), center: 0, width: 0, source: 2 }));
    expect(facts?.windowSource).toBe("none");
    expect(facts?.window).toBeNull();
  });

  it("never reads a colour frame's zero window as a window", () => {
    // remote.rs writes centre 0, width 0 and code 1 for a colour frame.
    const facts = readFrameFacts(
      record({ ...base(), kind: 1, sampleLen: 4 * 3 * 12, center: 0, width: 0, source: 1 }),
    );
    expect(facts?.kind).toBe("rgb");
    expect(facts?.windowSource).toBe("none");
    expect(facts?.window).toBeNull();
  });

  it("refuses a monochrome window of width 0 under a window-forming code", () => {
    expect(readFrameFacts(record({ ...base(), width: 0, source: 1 }))).toBeNull();
  });
});
