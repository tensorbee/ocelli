import { describe, expect, it } from "vitest";
import { VIDEO_ERROR_CODES } from "./video.js";
import { VIDEO_ERROR_CODES as PROTOCOL_CODES } from "./video-protocol.js";
import {
  decodeVideoQueryReadback, inspectVideoQueryPacket,
  normalizeVideoQueryPoint, normalizeVideoQueryRegion, packVideoQueryPacket,
  VideoQueryInputError, VideoQueryReadbackError,
} from "./video-query.js";
import type { VideoQueryExpectation, VideoQueryExpectedRow, VideoQueryRegionShapeInput } from "./video-query.js";

const target = { epoch: 7, frame: 3, revision: 2 ** 40 + 11 };
const pointId = 2 ** 40 + 1;
const regionId = 2 ** 40 + 2;
const pointExpectation: VideoQueryExpectedRow = { kind: 1, requestId: pointId, column: 1, row: 0 };
const regionExpectation: VideoQueryExpectedRow = { kind: 2, requestId: regionId };
const expected: VideoQueryExpectation = { ...target, rows: [pointExpectation, regionExpectation] };
const rectangle = { kind: "rectangle", corner: { column: -0.5, row: -0.5 },
  opposite: { column: 1.5, row: 0.5 } } as const;

// Independent fixtures from the approved ABI: output common32, point52,
// region144 and refusal32 payload bytes. No production packer is used.
function row(kind: number, id: number, code = 0): ArrayBuffer {
  const payload = code ? 32 : kind === 1 ? 52 : 144;
  const bytes = new ArrayBuffer(8 + payload);
  const view = new DataView(bytes);
  view.setUint16(0, kind, true); view.setUint16(2, 1, true);
  view.setUint32(4, payload, true); view.setBigUint64(8, BigInt(id), true);
  view.setUint32(16, code ? 0 : 1, true); view.setUint32(20, code, true);
  view.setUint32(24, target.epoch, true); view.setUint32(28, target.frame, true);
  view.setBigUint64(32, BigInt(target.revision), true);
  if (!code && kind === 1) {
    view.setUint32(40, 1, true); view.setUint32(44, 0, true);
    [20, 40, -3.5].forEach((value, i) => view.setFloat32(48 + i * 4, value, true));
  } else if (!code) {
    // First two samples of the hand-derived3x2 fixture, population sd.
    view.setUint32(40, 2, true); view.setFloat64(48, 2, true);
    [15, 5, 10, 20, 30, 10, 20, 40, 148.25, 151.75, -3.5, 300]
      .forEach((value, i) => view.setFloat64(56 + i * 8, value, true));
  }
  return bytes;
}

function envelope(rows: readonly ArrayBuffer[], global = 0): ArrayBuffer {
  const bytes = new Uint8Array(12 + rows.reduce((sum, item) => sum + item.byteLength, 0));
  const view = new DataView(bytes.buffer);
  view.setUint32(0, 1, true); view.setUint32(4, global, true);
  view.setUint32(8, rows.length, true);
  let at = 12;
  for (const item of rows) { bytes.set(new Uint8Array(item), at); at += item.byteLength; }
  return bytes.buffer;
}

function point() {
  return normalizeVideoQueryPoint({ ...target, requestId: pointId, column: 1, row: 0 });
}

function region(shape: VideoQueryRegionShapeInput = rectangle) {
  return normalizeVideoQueryRegion({ ...target, requestId: regionId, region: shape });
}

describe("video query input and packing", () => {
  it("shares the public catalogue and retains its numeric identities", () => {
    expect(VIDEO_ERROR_CODES).toBe(PROTOCOL_CODES);
    expect([PROTOCOL_CODES.QueryUnavailable, PROTOCOL_CODES.InvalidQuery,
      PROTOCOL_CODES.QueryLimit, PROTOCOL_CODES.QueryAllocation]).toEqual([21, 22, 23, 24]);
  });

  it("encodes independent input offsets, safe u64s and the u32 endpoint", () => {
    const bytes = packVideoQueryPacket([normalizeVideoQueryPoint({ ...target,
      requestId: pointId, column: 4294967295, row: 0 })]);
    const view = new DataView(bytes);
    expect(bytes.byteLength).toBe(40);
    expect([view.getUint16(0, true), view.getUint16(2, true), view.getUint32(4, true)])
      .toEqual([1, 1, 32]);
    expect(view.getBigUint64(8, true)).toBe(BigInt(pointId));
    expect(view.getBigUint64(24, true)).toBe(BigInt(target.revision));
    expect(view.getUint32(32, true)).toBe(4294967295);
    expect(inspectVideoQueryPacket(bytes).records[0]).toEqual({ kind: 1,
      requestId: pointId, ...target });
  });

  it("starts region pairs after its header and fixed32 payload, preserving shape/count", () => {
    const bytes = packVideoQueryPacket([region()]);
    const view = new DataView(bytes);
    expect(bytes.byteLength).toBe(72);
    expect(view.getUint32(4, true)).toBe(64);
    expect([view.getUint32(32, true), view.getUint32(36, true)]).toEqual([1, 2]);
    expect([40, 48, 56, 64].map(at => view.getFloat64(at, true)))
      .toEqual([-0.5, -0.5, 1.5, 0.5]);
  });

  it.each([-1, 0.5, NaN, Infinity, -Infinity, 4294967296])("refuses local point %s", value => {
    expect(() => normalizeVideoQueryPoint({ ...target, requestId: 1, column: value, row: 0 }))
      .toThrow(VideoQueryInputError);
  });

  it("snapshots getters and polygon vertices once, then ignores caller mutation", () => {
    let kindReads = 0, pointsReads = 0, columnReads = 0, rowReads = 0;
    const vertices = [{ get column() { columnReads += 1; return 1; },
      get row() { rowReads += 1; return 2; } }, { column: 3, row: 4 }, { column: 5, row: 6 }];
    const request = region({ get kind() { kindReads += 1; return "polygon" as const; },
      get points() { pointsReads += 1; return vertices; } });
    vertices[1] = { column: 99, row: 100 };
    const view = new DataView(packVideoQueryPacket([request]));
    expect([kindReads, pointsReads, columnReads, rowReads]).toEqual([1, 1, 1, 1]);
    expect([40, 48, 56, 64, 72, 80].map(at => view.getFloat64(at, true)))
      .toEqual([1, 2, 3, 4, 5, 6]);
    expect(Object.isFrozen(request.shape.pairs)).toBe(true);
  });

  it.each([
    null, {}, { ...rectangle, extra: 1 },
    { ...rectangle, corner: { column: NaN, row: 0 } },
    { kind: "ellipse", center: { column: 0, row: 0 }, radiusColumns: 0, radiusRows: 1 },
    { kind: "ellipse", center: { column: 0, row: 0 }, radiusColumns: 1, radiusRows: Infinity },
    { kind: "polygon", points: [{ column: 0, row: 0 }] },
    { kind: "polygon", points: Array.from({ length: 4001 }, () => ({ column: 0, row: 0 })) },
  ])("refuses malformed public region %#", shape => {
    // Deliberately invalid public inputs exercise runtime validation.
    expect(() => region(shape as VideoQueryRegionShapeInput)).toThrow(VideoQueryInputError);
  });

  it.each([false, true])("packs the maximum4000-vertex packet in either order, reverse=%s", reverse => {
    const polygon = region({ kind: "polygon", points: Array.from({ length: 4000 }, (_, i) =>
      ({ column: i, row: i + 0.5 })) });
    const requests = reverse ? [polygon, point()] : [point(), polygon];
    const bytes = packVideoQueryPacket(requests);
    expect(bytes.byteLength).toBe(64080);
    const inspected = inspectVideoQueryPacket(bytes);
    expect(inspected.records.map(item => item.requestId)).toEqual(requests.map(item => item.requestId));
    expect(inspected.records.every(item => item.revision === target.revision)).toBe(true);
    expect(Object.keys(inspected.records[reverse ? 0 : 1] ?? {}).sort())
      .toEqual(["epoch", "frame", "kind", "requestId", "revision"]);
  });

  it("transfers one owned packet and retains no sender buffer", () => {
    const bytes = packVideoQueryPacket([point(), region()]);
    const transferred = structuredClone(bytes, { transfer: [bytes] });
    expect(bytes.byteLength).toBe(0);
    expect(inspectVideoQueryPacket(transferred).recordCount).toBe(2);
  });

  it.each([NaN, 3.5])("rejects a proxy's malformed polygon length %s before reading vertices", length => {
    let vertexReads = 0;
    const vertices = new Proxy(Array.from({ length: 4 }, () => ({ column: 0, row: 0 })), {
      get(array, key, receiver) {
        if (key === "length") return length;
        vertexReads += 1;
        return Reflect.get(array, key, receiver);
      },
    });
    expect(() => region({ kind: "polygon", points: vertices })).toThrow(VideoQueryInputError);
    expect(vertexReads).toBe(0);
  });

  it("refuses unknown symbol and nonenumerable region or point keys", () => {
    const symbol = Symbol("extra");
    const hidden = Object.defineProperty({ ...rectangle }, "extra", { value: 1 });
    for (const shape of [{ ...rectangle, [symbol]: 1 }, hidden,
      { ...rectangle, corner: { ...rectangle.corner, [symbol]: 1 } }]) {
      expect(() => region(shape)).toThrow(VideoQueryInputError);
    }
  });

  it("turns throwing public getters into static local failures", () => {
    const corner = { get column(): number { throw new Error("caller private marker"); }, row: 0 };
    try { region({ ...rectangle, corner }); throw new Error("expected refusal"); }
    catch (error) {
      expect(error).toBeInstanceOf(VideoQueryInputError);
      expect(error instanceof VideoQueryInputError && error.code).toBe(0);
      expect(error instanceof Error && error.message).not.toContain("caller private marker");
    }
  });

  it("rejects duplicate kinds/ids, different targets and empty batches", () => {
    expect(() => packVideoQueryPacket([])).toThrow(VideoQueryInputError);
    expect(() => packVideoQueryPacket([point(), point()])).toThrow(VideoQueryInputError);
    expect(() => packVideoQueryPacket([point(), { ...region(), requestId: pointId }]))
      .toThrow(VideoQueryInputError);
    expect(() => packVideoQueryPacket([point(), { ...region(), epoch: 8 }]))
      .toThrow(VideoQueryInputError);
  });
});

describe("video query readback", () => {
  it.each([false, true])("walks mixed52/144 payloads and preserves unclipped immutable values, reverse=%s", reverse => {
    const rows = [row(1, pointId), row(2, regionId)];
    const got = decodeVideoQueryReadback(envelope(reverse ? rows.reverse() : rows), expected);
    const p = got.records.find(item => item.kind === 1);
    const r = got.records.find(item => item.kind === 2);
    expect(p?.ok && p.kind === 1 && p.rgb).toEqual([20, 40, -3.5]);
    expect(r?.ok && r.kind === 2 && r.b).toEqual({ mean: 148.25, sd: 151.75, min: -3.5, max: 300 });
    expect(r?.ok && r.kind === 2 && [r.count, r.area, r.paddingExcluded]).toEqual([2, 2, 0]);
    expect(Object.isFrozen(got.records)).toBe(true);
    expect(p?.ok && p.kind === 1 && Object.isFrozen(p.rgb)).toBe(true);
    expect(r?.ok && r.kind === 2 && Object.isFrozen(r.b)).toBe(true);
  });

  it.each([13, 14, 16, 17, 21, 22, 23, 24])("preserves native global and per-row refusal %s", code => {
    expect(decodeVideoQueryReadback(envelope([], code), expected))
      .toEqual({ globalCode: code, records: [] });
    const got = decodeVideoQueryReadback(envelope([row(1, pointId), row(2, regionId, code)]), expected);
    expect(got.records[1]).toEqual({ ok: false, kind: 2, requestId: regionId, code });
  });

  it("rejects duplicate rows that conceal the missing independent kind", () => {
    expect(() => decodeVideoQueryReadback(envelope([row(1, pointId), row(1, pointId)]), expected))
      .toThrow(VideoQueryReadbackError);
  });

  it.each([
    [0, "u16", 3], [2, "u16", 2], [4, "u32", 24], [4, "u32", 51],
    [16, "u32", 2], [20, "u32", 22], [24, "u32", 8], [28, "u32", 4],
    [40, "u32", 2], [48, "f32", NaN], [52, "f32", Infinity],
  ] as const)("refuses malformed point field at%s/%s=%s", (at, kind, value) => {
    const bytes = row(1, pointId), view = new DataView(bytes);
    if (kind === "u16") view.setUint16(at, value, true);
    else if (kind === "u32") view.setUint32(at, value, true);
    else view.setFloat32(at, value, true);
    expect(() => decodeVideoQueryReadback(envelope([bytes]), { ...target, rows: [pointExpectation] }))
      .toThrow(VideoQueryReadbackError);
  });

  it("rejects zero-code refusals, foreign or unsafe ids, wrong revisions and unsafe echoes", () => {
    const invalid = row(1, pointId, 22); new DataView(invalid).setUint32(20, 0, true);
    const foreign = row(1, pointId + 5);
    const unsafe = row(1, pointId); new DataView(unsafe).setBigUint64(8, 2n ** 53n, true);
    const wrongRevision = row(1, pointId); new DataView(wrongRevision).setBigUint64(32, 9n, true);
    const unsafeRevision = row(1, pointId); new DataView(unsafeRevision).setBigUint64(32, 2n ** 53n, true);
    for (const item of [invalid, foreign, unsafe, wrongRevision, unsafeRevision]) {
      expect(() => decodeVideoQueryReadback(envelope([item]), { ...target, rows: [pointExpectation] }))
        .toThrow(VideoQueryReadbackError);
    }
  });

  it("rejects region padding/nonfinite fields and malformed global envelopes", () => {
    for (const at of [44, 48, 56, 144]) {
      const bytes = row(2, regionId), view = new DataView(bytes);
      if (at === 44) view.setUint32(at, 1, true); else view.setFloat64(at, NaN, true);
      expect(() => decodeVideoQueryReadback(envelope([bytes]), { ...target, rows: [regionExpectation] }))
        .toThrow(VideoQueryReadbackError);
    }
    for (const bytes of [envelope([], 25), envelope([row(1, pointId)], 14),
      new Uint8Array(11).buffer, new Uint8Array(225).buffer]) {
      expect(() => decodeVideoQueryReadback(bytes, expected)).toThrow(VideoQueryReadbackError);
    }
  });

  it("rejects truncated/trailing rows and accepts a view's own exact range", () => {
    const bytes = envelope([row(1, pointId)]), spec = { ...target, rows: [pointExpectation] };
    for (const length of [12, 19, 43, 71]) {
      expect(() => decodeVideoQueryReadback(bytes.slice(0, length), spec)).toThrow(VideoQueryReadbackError);
    }
    const padded = new Uint8Array(bytes.byteLength + 8); padded.set(new Uint8Array(bytes), 4);
    expect(decodeVideoQueryReadback(padded.subarray(4, -4), spec).records).toHaveLength(1);
    expect(() => decodeVideoQueryReadback(padded.subarray(4), spec)).toThrow(VideoQueryReadbackError);
  });
});
