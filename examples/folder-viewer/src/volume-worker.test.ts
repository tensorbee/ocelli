/**
 * The volume worker's protocol contract, exercised in a mocked worker realm.
 *
 * F-203 slice D. The actual worker module is imported for its side effects:
 * it binds `self.onmessage` in this stubbed realm, exactly as a real worker
 * realm binds it. The five leaf library URLs the worker imports are aliased
 * to the real `@ocelli/core` sources through `vi.importActual`, so
 * `writeVolumeInstance`, `readPanicRecord`, `loadCore`,
 * `refuseUnknownOptions` and `OcelliError` are the landed implementations,
 * not test doubles. The volume glue is a namespace this test owns, shaped
 * like the wasm-pack web glue: a default initialiser returning the instance
 * exports and the named wrapper exports beside it. The mocked native surface
 * carries no real wasm and no `WebAssembly.Memory` views built in this file.
 *
 * The expected calls, messages and byte sequences below are transcribed from
 * the approved contract before the implementation was written: the message
 * contract of `volume-worker.js` with its per-kind own-key allowlists, the
 * volume session's ticketed bulk exports (`volume_alloc`,
 * `volume_bulk_ticket`, `volume_release_bulk`, `volume_stage`), the 56-byte
 * facts record, the 36-byte probe record and the 32-byte refused probe
 * record of `crates/ocelli-wasm/src/volume.rs`, and the section 17.3 ring
 * copy with its 16-byte header and 48-byte stride. The record fixtures in
 * this file are hand-built from those layouts, never produced by the worker
 * under test. The residency id 7, the series key 3, the viewport ids and
 * every patient-space number are synthetic.
 *
 * The refusal vocabulary the ring's codes name is pinned against the table
 * `VolumeRefusal::code` and `VolumeRefusal::name` state in
 * `crates/ocelli-wasm/src/volume.rs`, the one table both vocabularies live
 * in: 8 too-few-slices, 22 residency-exceeded, 31 wrong-residency, 34
 * capacity, 37 plane-incomplete, 38 oversize-plane, 40 second-interpolant,
 * 59 cursor-uid-too-long, and F-253's slab rows 60 to 67.
 *
 * A thrown `WebAssembly.RuntimeError` from a mocked export is unit evidence
 * for the trap path only. The unit mocks are not real worker or browser
 * proof, and the browser halves are the mpr.mjs browser case's, slice E.
 */

/// <reference lib="webworker" />

import { readFileSync } from "node:fs";
import { describe, expect, it, vi } from "vitest";

/** The exact leaf URLs the worker imports, and the glue URL it lazy-loads. */
const BULK_URL = "/lib/ocelli-core/bulk.js";
const PANIC_URL = "/lib/ocelli-core/panic.js";
const LOAD_URL = "/lib/ocelli-core/load.js";
const OPTIONS_URL = "/lib/ocelli-core/options.js";
const ERROR_URL = "/lib/ocelli-core/ocelli-error.js";
const GLUE_URL = "/lib/ocelli-volume/ocelli_wasm.js";

/** The worker module, imported through a plain string variable so the raw
 * JavaScript file needs no declaration stub in this slice. */
const WORKER_URL: string = "./volume-worker.js";

/** Fixture identities and contract constants. All are synthetic. */
const MEMORY_BYTES = 65536;
const SLOT_PTR = 1024;
const PANIC_PTR = 16384;
const PANIC_RECORD_BYTES = 528;
const RESIDENCY = 7;
const SERIES = 3;
const CAPACITY = 8;
/** `ERROR_CODE.Panicked` in `errors.ts`, the fallback trap code. */
const PANIC_FALLBACK = 1;

interface WorkerRealm {
  onmessage: ((event: MessageEvent) => void) | null;
  postMessage: (message: unknown, transfer?: Transferable[]) => void;
  __ocelliVolumeProbe?: () => {
    capacity: number;
    refusalNames: ReadonlyMap<number, string>;
    cells: number;
  };
}

interface SelfPost {
  message: Record<string, unknown>;
  transfer?: Transferable[];
}

/** The 64-byte facts record, hand-built from `PlaneFacts::encode`: the
 * residency id u64 at 0..8, the viewport u32 at 8..12, width and height
 * u32 at 12..20, the two millimetre steps f64 at 20..36, the absent count
 * u32 at 36..40, the four letters at 40..44 in left, right, top, bottom
 * order, D9's applied window: the centre f32 at 44..48, the width f32
 * at 48..52, the VOI LUT Function wire code u8 at 52 and three zero bytes,
 * and F-253's trailing maximum: the thickness a slab over the plane admits
 * as an f64 at 56..64. The letters spell L, R, H, F. */
function factsRecord(viewport = 2, maxThicknessMm = 6.4): Uint8Array {
  const bytes = new Uint8Array(64);
  const view = new DataView(bytes.buffer);
  view.setBigUint64(0, BigInt(RESIDENCY), true);
  view.setUint32(8, viewport, true);
  view.setUint32(12, 4, true);
  view.setUint32(16, 3, true);
  view.setFloat64(20, 1.5, true);
  view.setFloat64(28, 0.75, true);
  view.setUint32(36, 0, true);
  bytes.set([76, 82, 72, 70], 40);
  view.setFloat32(44, -823, true);
  view.setFloat32(48, 400, true);
  view.setUint8(52, 0);
  view.setFloat64(56, maxThicknessMm, true);
  return bytes;
}

/** The 96-byte slab facts record, hand-built from `SlabFacts::encode`: the
 * 64-byte facts record's fields, then the sample count u32 at 64..68, the
 * blend wire code u32 at 68..72, the step f64 at 72..80, the thickness f64
 * at 80..88 and the drawn still index f64 at 88..96. */
function slabFactsRecord(viewport = 2): Uint8Array {
  const bytes = new Uint8Array(96);
  bytes.set(factsRecord(viewport, 3.2));
  const view = new DataView(bytes.buffer);
  view.setUint32(64, 5, true);
  view.setUint32(68, 2, true);
  view.setFloat64(72, 1.6, true);
  view.setFloat64(80, 4.8, true);
  view.setFloat64(88, 2, true);
  return bytes;
}

/** The 36-byte probe record: the residency id u64 at 0..8, the modality
 * value f32 at 8..12 and the patient point as three f64 at 12..36. */
function probeRecord(value = -800): Uint8Array {
  const bytes = new Uint8Array(36);
  const view = new DataView(bytes.buffer);
  view.setBigUint64(0, BigInt(RESIDENCY), true);
  view.setFloat32(8, value, true);
  view.setFloat64(12, 10, true);
  view.setFloat64(20, 20, true);
  view.setFloat64(28, 30, true);
  return bytes;
}

/** The 32-byte refused probe record: the handle u64 at 0..8, the refusal's
 * code u32 at 8..12 and the name NUL-padded to 20 bytes at 12..32. */
function probeRefusalRecord(code = 31, name = "wrong-residency"): Uint8Array {
  const bytes = new Uint8Array(32);
  const view = new DataView(bytes.buffer);
  view.setBigUint64(0, BigInt(RESIDENCY), true);
  view.setUint32(8, code, true);
  bytes.set([...name].map((char) => char.charCodeAt(0)), 12);
  return bytes;
}

/** The cursor reply's fixed record, hand-built from the pinned layout of
 * `crates/ocelli-wasm/src/volume.rs`: one 88-byte header, the point as
 * three f64 at 0..24 and the source UID NUL-padded to 64 bytes at 24..88,
 * then one 68-byte record per target: the residency id u64 at 0..8, the
 * held plane's stamp mode u32 at 8..12, the stamp's still index f64 at
 * 12..20, the two oblique angles f32 at 20..28, the status u32 at 28..32,
 * the moved index f64 at 32..40, the signed distance f64 at 40..48, the
 * page point as two f64 at 48..64, the threshold flag u8 at 64 and the
 * outside flag u8 at 65, little-endian throughout. The fixture target
 * record names an axial stamp at index 2 with status moved to index 4,
 * distance 1 mm, page (1.5, 3.5), and echoes the fixture residency the
 * message's target series resolves to, the echo the export's own record
 * carries. */
function cursorRecord(
  targets: number,
  overrides: {
    point?: [number, number, number];
    frame?: string;
    residencyId?: number;
    status?: number;
  } = {},
): Uint8Array {
  const bytes = new Uint8Array(88 + targets * 68);
  const view = new DataView(bytes.buffer);
  const [px, py, pz] = overrides.point ?? [10, 20, 30];
  view.setFloat64(0, px, true);
  view.setFloat64(8, py, true);
  view.setFloat64(16, pz, true);
  bytes.set([...(overrides.frame ?? "2.25.203")].map((char) => char.charCodeAt(0)), 24);
  for (let index = 0; index < targets; index += 1) {
    const start = 88 + index * 68;
    view.setBigUint64(start, BigInt(overrides.residencyId ?? RESIDENCY), true);
    view.setUint32(start + 8, 1, true);
    view.setFloat64(start + 12, 2, true);
    view.setUint32(start + 28, overrides.status ?? 1, true);
    view.setFloat64(start + 32, 4, true);
    view.setFloat64(start + 40, 1, true);
    view.setFloat64(start + 48, 1.5, true);
    view.setFloat64(start + 56, 3.5, true);
    view.setUint8(start + 64, 0);
    view.setUint8(start + 65, 0);
  }
  return bytes;
}

/** One section 17.3 ring copy: the 16-byte header, then `events` records of
 * the 48-byte stride. `payload` is the event's 32-byte payload. */
function ringBytes(events: Array<{ kind: number; viewport: number; payload: Uint8Array }>): Uint8Array {
  const bytes = new Uint8Array(16 + events.length * 48);
  const view = new DataView(bytes.buffer);
  view.setUint32(0, events.length, true);
  view.setUint32(4, 0, true);
  view.setUint32(8, 256, true);
  view.setUint32(12, 0, true);
  events.forEach((event, index) => {
    const start = 16 + index * 48;
    view.setUint32(start, event.kind, true);
    view.setUint32(start + 4, event.viewport, true);
    view.setBigUint64(start + 8, BigInt(index + 1), true);
    bytes.set(event.payload, start + 16);
  });
  return bytes;
}

/** A refused ring event's payload: the residency id at 0..8 and the
 * refusal's code at 8..12, the layout `push_refused` writes. */
function refusedPayload(residency: number, code: number): Uint8Array {
  const payload = new Uint8Array(32);
  const view = new DataView(payload.buffer);
  view.setBigUint64(0, BigInt(residency), true);
  view.setUint32(8, code, true);
  return payload;
}

interface GlueFixture {
  glue: Record<string, unknown>;
  backing: ArrayBuffer;
  calls: string[];
  inits: () => number;
  nextRing: (bytes: Uint8Array) => void;
  /** The code `volume_refusal_code` answers, the record the worker names a
   * construct, plane or window refusal from, S3. */
  setRefusal: (code: number) => void;
  /** The maximum `volume_refusal_max` answers, the refusal record's own
   * field, D1 and S1's lead ruling after slice 3b review pass 6. */
  setRefusalMax: (max?: number) => void;
}

function makeGlue(overrides: Record<string, unknown> = {}): GlueFixture {
  const backing = new ArrayBuffer(MEMORY_BYTES);
  const memory = { buffer: backing };
  const calls: string[] = [];
  let inits = 0;
  const ticket = 77;
  let lastRefusal = 0;
  let lastRefusalMax: number | undefined = undefined;
  let nextRingBytes: Uint8Array = new Uint8Array(16);
  const glue: Record<string, unknown> = {
    default: async () => {
      inits += 1;
      return { memory };
    },
    install_panic_hook: () => {
      calls.push("install_panic_hook");
    },
    panic_record_ptr: () => {
      calls.push("panic_record_ptr");
      return PANIC_PTR;
    },
    panic_record_len: () => {
      calls.push("panic_record_len");
      return PANIC_RECORD_BYTES;
    },
    volume_alloc: (len: number) => {
      calls.push(`volume_alloc:${len}`);
      return SLOT_PTR;
    },
    volume_alloc_segmentation: (
      viewport: number, handle: number, revision: number, style: number, len: number,
    ) => {
      calls.push(`volume_alloc_segmentation:${viewport}:${handle}:${revision}:${style}:${len}`);
      return SLOT_PTR;
    },
    volume_bulk_ticket: () => {
      calls.push("volume_bulk_ticket");
      return ticket;
    },
    volume_release_bulk: (captured: number) => {
      calls.push(`volume_release_bulk:${captured}`);
      return 1;
    },
    volume_stage: (
      captured: number, len: number, series: number, instance: number,
      stack: number, kind: number, boundary: string,
    ) => {
      calls.push(`volume_stage:${captured}:${len}:${series}:${instance}:${stack}:${kind}:${boundary}`);
      return 1;
    },
    volume_construct: (series: number, viewport: number) => {
      calls.push(`volume_construct:${series}:${viewport}`);
      return RESIDENCY;
    },
    volume_plane: (
      handle: number, viewport: number, mode: number,
      index: number, horizontal: number, vertical: number,
    ) => {
      calls.push(`volume_plane:${handle}:${viewport}:${mode}:${index}:${horizontal}:${vertical}`);
      return 1;
    },
    volume_window: (
      handle: number, viewport: number, centre: number,
      width: number, invert: number, fn: number,
    ) => {
      calls.push(`volume_window:${handle}:${viewport}:${centre}:${width}:${invert}:${fn}`);
      return 1;
    },
    volume_probe: (handle: number, viewport: number, column: number, row: number) => {
      calls.push(`volume_probe:${handle}:${viewport}:${column}:${row}`);
      return probeRecord();
    },
    volume_cursor_cell: (
      handle: number, viewport: number, column: number, row: number,
      targets: number[],
    ) => {
      calls.push(
        `volume_cursor_cell:${handle}:${viewport}:${column}:${row}:${targets.join(",")}`,
      );
      return cursorRecord(1);
    },
    volume_cursor_point: (x: number, y: number, z: number, frame: string, targets: number[]) => {
      calls.push(`volume_cursor_point:${x}:${y}:${z}:${frame}:${targets.join(",")}`);
      return cursorRecord(1);
    },
    volume_acquired_facts: () => new Uint8Array(),
    volume_facts: (viewport: number) => {
      calls.push(`volume_facts:${viewport}`);
      return factsRecord(viewport);
    },
    volume_slab: (
      handle: number, viewport: number, mode: number,
      index: number, horizontal: number, vertical: number,
      thicknessMm: number, blend: number,
    ) => {
      calls.push(
        `volume_slab:${handle}:${viewport}:${mode}:${index}:${horizontal}:${vertical}:${thicknessMm}:${blend}`,
      );
      return 1;
    },
    volume_slab_facts: (viewport: number) => {
      calls.push(`volume_slab_facts:${viewport}`);
      return slabFactsRecord(viewport);
    },
    volume_release: (series: number, viewport: number) => {
      calls.push(`volume_release:${series}:${viewport}`);
      return 1;
    },
    volume_residency: (series: number) => {
      calls.push(`volume_residency:${series}`);
      return series === SERIES ? RESIDENCY : 0;
    },
    volume_extents: (handle: number) => {
      calls.push(`volume_extents:${handle}`);
      // D1: the wasm-bindgen export answers a typed array, the shape the
      // page never adopts as plain data, so the stub answers the export's
      // own shape and the reply's conversion is what the rows assert.
      return handle === RESIDENCY ? new Uint32Array([4, 3, 3]) : new Uint32Array(0);
    },
    volume_refusal_code: () => lastRefusal,
    volume_refusal_max: () => lastRefusalMax,
    volume_drain_events: () => {
      calls.push("volume_drain_events");
      const drained = nextRingBytes;
      nextRingBytes = new Uint8Array(16);
      return drained;
    },
    attachVolumeCanvas: async (
      viewport: number, _canvas: OffscreenCanvas,
      width: number, height: number, dpr: number,
    ) => {
      calls.push(`attachVolumeCanvas:${viewport}:${width}:${height}:${dpr}`);
      return 1;
    },
    resizeVolumeCanvas: async (
      viewport: number, _canvas: OffscreenCanvas,
      width: number, height: number, dpr: number,
    ) => {
      calls.push(`resizeVolumeCanvas:${viewport}:${width}:${height}:${dpr}`);
      return 1;
    },
    ...overrides,
  };
  return {
    glue,
    backing,
    calls,
    inits: () => inits,
    nextRing: (bytes: Uint8Array) => {
      nextRingBytes = bytes;
    },
    setRefusal: (code: number) => {
      lastRefusal = code;
    },
    setRefusalMax: (max?: number) => {
      lastRefusalMax = max;
    },
  };
}

class StubOffscreenCanvas {
  constructor(
    public width: number,
    public height: number,
  ) {}
  getContext(kind: string): unknown {
    return { kind };
  }
}

const timerCallbacks: Array<() => void> = [];
const timerRequests: number[] = [];
let nextTimerHandle = 500;

const realSetTimeout = globalThis.setTimeout.bind(globalThis);
const realSleep = (ms: number) =>
  new Promise((resolve) => {
    realSetTimeout(resolve, ms);
  });

async function boot(fixture: GlueFixture): Promise<WorkerRealm> {
  vi.resetModules();
  const posts: SelfPost[] = [];
  selfPosts = posts;
  vi.doMock(BULK_URL, async () => await vi.importActual("../../../packages/core/src/bulk.js"));
  vi.doMock(PANIC_URL, async () => await vi.importActual("../../../packages/core/src/panic.js"));
  vi.doMock(LOAD_URL, async () => await vi.importActual("../../../packages/core/src/load.js"));
  vi.doMock(OPTIONS_URL, async () => await vi.importActual("../../../packages/core/src/options.js"));
  vi.doMock(ERROR_URL, async () => await vi.importActual("../../../packages/core/src/ocelli-error.js"));
  vi.doMock(GLUE_URL, () => fixture.glue);
  timerCallbacks.length = 0;
  timerRequests.length = 0;
  vi.stubGlobal("self", {
    onmessage: null,
    postMessage: (message: unknown, transfer?: Transferable[]) => {
      posts.push({ message: message as Record<string, unknown>, transfer: transfer ?? [] });
    },
    addEventListener: () => undefined,
    removeEventListener: () => undefined,
  });
  class RealmCanvas extends StubOffscreenCanvas {}
  vi.stubGlobal("OffscreenCanvas", RealmCanvas);
  vi.stubGlobal("setTimeout", (fn: unknown, ms: number) => {
    timerCallbacks.push(fn as () => void);
    timerRequests.push(ms);
    const handle = nextTimerHandle++;
    return handle;
  });
  vi.stubGlobal("clearTimeout", () => undefined);
  await import(WORKER_URL);
  const realm = self as unknown as WorkerRealm;
  expect(realm.onmessage).toBeTypeOf("function");
  return realm;
}

// Each boot gets its own log, and each realm's postMessage closes over the
// log of the boot that made it, so a reply a previous test's worker posts
// late, under load, lands in that test's log and never in the next one's.
let selfPosts: SelfPost[] = [];

function send(realm: WorkerRealm, data: unknown): void {
  realm.onmessage?.(new MessageEvent("message", { data }));
}

async function until<T>(probe: () => T | undefined, what: string): Promise<T> {
  for (let attempt = 0; attempt < 500; attempt += 1) {
    const found = probe();
    if (found !== undefined) {
      return found;
    }
    await realSleep(2);
  }
  throw new Error(`timed out waiting for ${what}`);
}

function latestEntry(
  matches: (message: Record<string, unknown>) => boolean,
): SelfPost | undefined {
  for (let index = selfPosts.length - 1; index >= 0; index -= 1) {
    const entry = selfPosts[index]!;
    if (matches(entry.message)) {
      return entry;
    }
  }
  return undefined;
}

function latestReply(id: number, kind: string): Record<string, unknown> | undefined {
  return latestEntry((message) => message.kind === kind && message.id === id)?.message;
}

async function waitReply(id: number, kind: string): Promise<Record<string, unknown>> {
  return until(() => latestReply(id, kind), `a ${kind} reply for id ${id}`);
}

/** The stage message that binds a cell's dedicated canvas. The page owns
 * the generation, so the bind carries the page's value for the cell. */
function stageMessage(overrides: Record<string, unknown> = {}): Record<string, unknown> {
  return {
    kind: "stage",
    id: 1,
    viewport: 2,
    canvas: new OffscreenCanvas(8, 4),
    width: 8,
    height: 4,
    dpr: 1,
    generation: 1,
    ...overrides,
  };
}

/** Bind one cell and wait for its ok reply, returning the realm. */
async function bindCell(
  fixture: GlueFixture,
  viewport = 2,
  id = 1,
  overrides: Record<string, unknown> = {},
): Promise<WorkerRealm> {
  const realm = await boot(fixture);
  send(realm, stageMessage({ id, viewport, ...overrides }));
  const reply = await waitReply(id, "status");
  expect(reply.ok).toBe(true);
  return realm;
}

const FUSION_SERIAL = 0xfedc_ba98_7654_3210n;
const FUSION_BACK = { series: 9, residencyId: 13 };
const FUSION_FRONT = { series: 10, residencyId: 29 };

function fusionRunningRequest() {
  return {
    kind: "fusion", id: 3, viewport: 2, generation: 1, serial: FUSION_SERIAL, mode: 2, index: 7,
    back: { ...FUSION_BACK, centre: -10, width: 20, opacity: 0.25, invert: 1, function: 2, preset: 0 },
    front: { ...FUSION_FRONT, centre: 101.5, width: 9, opacity: 0.75, invert: 0, function: 0, preset: 1 },
  };
}

function writeFusionTicket(reply: DataView, serial = FUSION_SERIAL) {
  reply.setUint32(0, 0, true);
  reply.setBigUint64(4, serial, true);
  reply.setUint32(12, FUSION_BACK.residencyId, true);
  reply.setUint32(16, FUSION_FRONT.residencyId, true);
}

function writeFusionFacts(reply: DataView, serial = FUSION_SERIAL) {
  writeFusionTicket(reply, serial);
  reply.setUint32(20, 48, true);
  reply.setUint32(24, 32, true);
  for (const [index, lane] of [2.5, 3, 72, 48].entries()) reply.setFloat32(28 + index * 4, lane, true);
  reply.setBigUint64(44, 5n, true);
  reply.setBigUint64(52, 0x1_0000_0007n, true);
  reply.setUint32(60, 1, true);
  reply.setBigUint64(64, 3n, true);
  reply.setBigUint64(72, 1536n, true);
}

function fusionResidency(series: number): number {
  if (series === FUSION_BACK.series) return FUSION_BACK.residencyId;
  if (series === FUSION_FRONT.series) return FUSION_FRONT.residencyId;
  return 0;
}

it("qualifies a detached remote overlay's native initial window without altering the existing prepare record", async () => {
  const prepare = vi.fn((request: DataView, reply: DataView) => {
    expect(request.byteLength).toBe(24);
    expect(request.getUint32(20, true)).toBe(0);
    expect(reply.byteLength).toBe(40);
    writeFusionTicket(reply);
    reply.setUint32(20, 1, true);
    reply.setFloat32(24, -25, true);
    reply.setFloat32(28, 1.5, true);
    reply.setUint32(32, 0, true);
    reply.setUint32(36, 2, true);
    return true;
  });
  const realm = await bindCell(makeGlue({ volume_fusion_prepare: prepare, volume_residency: fusionResidency }));
  const request = { kind: "fusion-prepare", id: 30, viewport: 2, generation: 1, initialFrontWindow: true, back: FUSION_BACK };
  send(realm, { ...request, front: { ...FUSION_FRONT, residencyId: 0 } });
  expect(await waitReply(30, "fusionPrepared")).toMatchObject({ ok: true, serial: FUSION_SERIAL,
    back: FUSION_BACK, front: FUSION_FRONT, initialFrontWindow: { centre: -25, width: 1.5, invert: 0, function: 2 } });
  send(realm, { ...request, id: 31, front: FUSION_FRONT });
  expect(await waitReply(31, "status")).toMatchObject({ ok: false, code: "InvalidValue" });
  expect(prepare).toHaveBeenCalledOnce();
});

describe("the private F-254 fusion worker adapter", () => {
  it("keeps the lost fusion draw refused and delays later draws until recovery completes", async () => {
    let rebuilt: (value: number) => void = () => undefined;
    const rebuilding = new Promise<number>((resolve) => { rebuilt = resolve; });
    const recover = vi.fn(() => rebuilding);
    const draw = vi.fn((request: DataView, reply: DataView) => {
      expect(request.byteLength).toBe(80);
      if (draw.mock.calls.length === 1) reply.setUint32(0, 32, true);
      else writeFusionFacts(reply);
      return true;
    });
    const realm = await bindCell(makeGlue({ volume_fusion_draw: draw, volumeRecover: recover, volume_residency: fusionResidency }));
    const request = fusionRunningRequest();
    send(realm, { ...request, id: 20 });
    await vi.waitFor(() => expect(recover).toHaveBeenCalledOnce());
    send(realm, { ...request, id: 21 });
    await realSleep(0);
    expect(draw).toHaveBeenCalledOnce();
    rebuilt(1);
    expect(await waitReply(20, "status")).toMatchObject({ ok: false, name: "device-lost", viewport: 2, generation: 1 });
    expect(await waitReply(21, "fusionFacts")).toMatchObject({ ok: true, serial: FUSION_SERIAL });
    expect(draw).toHaveBeenCalledTimes(2);
  });

  it("preserves the named device refusal if recovery itself is unavailable", async () => {
    const recover = vi.fn(async () => { throw new Error("Device recreation is unavailable"); });
    const draw = vi.fn((request: DataView, reply: DataView) => {
      expect(request.byteLength).toBe(80);
      reply.setUint32(0, 32, true);
      return true;
    });
    const realm = await bindCell(makeGlue({ volume_fusion_draw: draw, volumeRecover: recover, volume_residency: fusionResidency }));
    send(realm, fusionRunningRequest());
    expect(await waitReply(3, "status")).toMatchObject({ ok: false, name: "device-lost" });
    expect(latestReply(3, "fusionFacts")).toBeUndefined();
    expect(recover).toHaveBeenCalledOnce();
    expect(draw).toHaveBeenCalledOnce();
  });

  it("correlates the native physical extent and rejects mismatched resize facts", async () => {
    const draw = vi.fn((request: DataView, reply: DataView) => {
      expect(request.byteLength).toBe(104);
      expect(reply.byteLength).toBe(88);
      expect([80, 88, 96].map((at) => request.getFloat64(at, true))).toEqual([420, 310, 1.5]);
      writeFusionFacts(reply);
      reply.setUint32(80, draw.mock.calls.length === 1 ? 629 : 630, true);
      reply.setUint32(84, 465, true);
      return true;
    });
    const realm = await bindCell(makeGlue({ volume_fusion_draw: draw, volume_residency: fusionResidency }));
    const resize = { kind: "fusion", viewport: 2, generation: 1, serial: FUSION_SERIAL, mode: 2, index: 7,
      back: { ...FUSION_BACK, centre: -10, width: 20, opacity: 0.25, invert: 1, function: 2, preset: 0 },
      front: { ...FUSION_FRONT, centre: 101.5, width: 9, opacity: 0.75, invert: 0, function: 0, preset: 1 },
      extent: { width: 420, height: 310, dpr: 1.5 } };
    send(realm, { ...resize, id: 20 });
    expect(await waitReply(20, "status")).toMatchObject({ ok: false, name: "fusion-not-presented" });
    send(realm, { ...resize, id: 21 });
    expect(await waitReply(21, "fusionFacts")).toMatchObject({ ok: true, serial: FUSION_SERIAL, extent: [630, 465] });
    send(realm, { ...resize, id: 22, extent: { ...resize.extent, viewport: 1 } });
    expect(await waitReply(22, "status")).toMatchObject({ ok: false, code: "UnknownOption" });
    expect(draw).toHaveBeenCalledTimes(2);
  });

  it("packs exact little-endian records and returns correlated applied facts and lossless release", async () => {
    const prepare = vi.fn((request: DataView, reply: DataView) => {
      expect(request.byteLength).toBe(24);
      expect(reply.byteLength).toBe(20);
      expect([0, 4, 8, 12, 16, 20].map((at) => request.getUint32(at, true))).toEqual([2, 1, 9, 13, 10, 0]);
      writeFusionTicket(reply);
      return true;
    });
    const draw = vi.fn((request: DataView, reply: DataView) => {
      expect(request.byteLength).toBe(80);
      expect(reply.byteLength).toBe(80);
      expect([0, 4, 16, 20, 24, 28].map((at) => request.getUint32(at, true))).toEqual([2, 1, 13, 29, 2, 7]);
      expect(request.getBigUint64(8, true)).toBe(FUSION_SERIAL);
      expect([32, 36, 40, 56, 60, 64].map((at) => request.getFloat32(at, true))).toEqual([-10, 20, 0.25, 101.5, 9, 0.75]);
      expect([44, 48, 52, 68, 72, 76].map((at) => request.getUint32(at, true))).toEqual([1, 2, 0, 0, 0, 1]);
      writeFusionFacts(reply);
      return true;
    });
    const release = vi.fn(() => true);
    const realm = await bindCell(makeGlue({
      volume_fusion_prepare: prepare, volume_fusion_draw: draw,
      volume_fusion_release: release, volume_residency: fusionResidency,
    }));
    send(realm, { kind: "fusion-prepare", id: 2, viewport: 2, generation: 1,
      back: FUSION_BACK, front: { ...FUSION_FRONT, residencyId: 0 } });
    const pair = { ok: true, viewport: 2, generation: 1, serial: FUSION_SERIAL, back: FUSION_BACK, front: FUSION_FRONT };
    expect(await waitReply(2, "fusionPrepared")).toEqual({ kind: "fusionPrepared", id: 2, ...pair });
    send(realm, fusionRunningRequest());
    expect(await waitReply(3, "fusionFacts")).toEqual({ kind: "fusionFacts", id: 3, ...pair,
      mode: 2, index: 7, width: 48, height: 32, rect: [2.5, 3, 72, 48], sampleUploads: 5n, submissions: 0x1_0000_0007n,
      ready: true, absentBack: 3, absentFront: 1536 });
    send(realm, { kind: "fusion-release", id: 4, viewport: 2, generation: 1, serial: FUSION_SERIAL });
    expect(await waitReply(4, "status")).toEqual({
      kind: "status", id: 4, ok: true, viewport: 2, generation: 1, released: true,
    });
    expect(prepare).toHaveBeenCalledTimes(1);
    expect(draw).toHaveBeenCalledTimes(1);
    expect(release).toHaveBeenCalledExactlyOnceWith(2, 1, 0x7654_3210, 0xfedc_ba98);
  });

  it("refuses malformed envelopes, stale generations and unrelated series before drawing", async () => {
    const draw = vi.fn(() => true);
    const realm = await bindCell(makeGlue({ volume_fusion_draw: draw, volume_residency: fusionResidency }));
    const valid = fusionRunningRequest();
    const badRequests = [
      [{ ...valid, id: 10, buffer: new ArrayBuffer(4) }, "UnknownOption"],
      [{ ...valid, id: 11, front: { ...valid.front, buffer: new ArrayBuffer(4) } }, "UnknownOption"],
      [{ ...valid, id: 12, serial: Number(valid.serial) }, "InvalidValue"],
      [{ ...valid, id: 13, front: { ...valid.front, centre: Number.MAX_VALUE } }, "InvalidValue"],
      [{ ...valid, id: 14, generation: 0 }, "InvalidValue"],
      [{ ...valid, id: 15, front: { ...valid.front, series: valid.back.series } }, "wrong-residency"],
      [{ ...valid, id: 16, front: { ...valid.front, residencyId: 0 } }, "InvalidValue"],
      [{ ...valid, id: 17, mode: 4 }, "InvalidValue"],
      [{ ...valid, id: 18, front: { ...valid.front, claim: FUSION_SERIAL } }, "UnknownOption"],
    ] as const;
    for (const [request, name] of badRequests) {
      send(realm, request);
      expect(await waitReply(request.id, "status")).toMatchObject({ ok: false, name });
    }
    expect(draw).not.toHaveBeenCalled();
  });

  it("returns one exact fusion grid point and keeps absent source values distinct", async () => {
    const probe = vi.fn((request: DataView, reply: DataView) => {
      expect(request.byteLength).toBe(40);
      expect(reply.byteLength).toBe(72);
      expect([0, 4, 16, 20, 24, 28, 32, 36].map((at) => request.getUint32(at, true)))
        .toEqual([2, 1, 13, 29, 0, 1, 1, 0]);
      expect(request.getBigUint64(8, true)).toBe(FUSION_SERIAL);
      writeFusionTicket(reply);
      reply.setUint32(24, 1, true);
      reply.setUint32(28, 1, true);
      reply.setUint32(36, 3, true);
      reply.setFloat64(40, 1, true);
      reply.setFloat64(56, 2, true);
      reply.setFloat32(64, 1, true);
      reply.setFloat32(68, 35, true);
      return true;
    });
    const realm = await bindCell(makeGlue({ volume_fusion_probe: probe, volume_residency: fusionResidency }));
    const address = { viewport: 2, generation: 1, serial: FUSION_SERIAL,
      mode: 0, index: 1, column: 1, row: 0, back: FUSION_BACK, front: FUSION_FRONT };
    send(realm, { kind: "fusion-probe", id: 27, ...address });
    expect(await waitReply(27, "fusionProbe")).toEqual({
      kind: "fusionProbe", id: 27, ok: true, ...address, point: [1, 0, 2], backValue: 1, frontValue: 35,
    });
    probe.mockImplementationOnce((request, reply) => {
      expect(request.getUint32(32, true)).toBe(1);
      writeFusionTicket(reply);
      reply.setUint32(24, 1, true);
      reply.setUint32(28, 1, true);
      reply.setUint32(36, 1, true);
      reply.setFloat64(40, 1, true);
      reply.setFloat64(56, 2, true);
      reply.setFloat32(64, 1, true);
      reply.setFloat32(68, 35, true);
      return true;
    });
    send(realm, { kind: "fusion-probe", id: 28, ...address });
    expect(await waitReply(28, "fusionProbe")).toMatchObject({ ok: true, backValue: 1, frontValue: null });
    probe.mockImplementationOnce((_request, reply) => {
      writeFusionTicket(reply);
      reply.setUint32(24, 1, true);
      reply.setUint32(28, 2, true);
      return true;
    });
    send(realm, { kind: "fusion-probe", id: 29, ...address });
    expect(await waitReply(29, "status")).toMatchObject({ ok: false, code: 80, name: "fusion-not-presented" });
    expect(latestReply(29, "fusionProbe")).toBeUndefined();
    send(realm, { kind: "fusion-probe", id: 30, ...address, front: { ...address.front, residencyId: 0 } });
    expect(await waitReply(30, "status")).toMatchObject({ ok: false, name: "InvalidValue" });
    expect(probe).toHaveBeenCalledTimes(3);
  });

  it("stages exact detached local bytes and sends the claim only in an extended prepare record", async () => {
    let finish: () => void = () => {};
    const initialize = vi.fn(() => new Promise<void>((resolve) => { finish = resolve; }));
    const decodeUrl = "/lib/ocelli-wasm-decode/ocelli_wasm.js";
    vi.doMock(decodeUrl, () => ({
      default: initialize,
      volumeCodecAvailable: () => true,
      beginVolumeFrame: () => true,
      appendVolumeFragment: () => true,
      decodeVolumeFrame: () => true,
      copyVolumeFrame: () => true,
      discardVolumeFrame: () => {},
    }));
    const claim = vi.fn(() => FUSION_SERIAL);
    const stage = vi.fn(() => 1);
    const prepare = vi.fn((request: DataView, reply: DataView) => {
      expect(request.byteLength).toBe(40);
      expect(reply.byteLength).toBe(20);
      expect([0, 4, 8, 12, 16, 20].map((at) => request.getUint32(at, true))).toEqual([2, 1, 9, 13, 10, 0]);
      expect(request.getBigUint64(24, true)).toBe(0n);
      expect(request.getBigUint64(32, true)).toBe(FUSION_SERIAL);
      writeFusionTicket(reply);
      return true;
    });
    prepare.mockImplementationOnce((_request, reply) => {
      reply.setUint32(0, 96, true);
      return true;
    });
    const ordinary = vi.fn(() => 1);
    const fixture = makeGlue({ volume_fusion_claim_local: claim, volume_fusion_stage_local: stage,
      volume_fusion_prepare: prepare, volume_stage: ordinary, volume_residency: fusionResidency });
    const realm = await bindCell(fixture);
    const owner = { viewport: 2, generation: 1, series: FUSION_FRONT.series };
    send(realm, { kind: "fusion-local-claim", id: 30, ...owner });
    expect(await waitReply(30, "status")).toEqual({ kind: "status", id: 30, ok: true, ...owner, claim: FUSION_SERIAL });
    send(realm, { kind: "fusion-local-bytes", id: 31, ...owner, claim: FUSION_SERIAL,
      index: 5, buffer: new Uint8Array([4, 8, 12]).buffer });
    expect(await waitReply(31, "status")).toEqual({ kind: "status", id: 31, ok: true, ...owner, claim: FUSION_SERIAL, index: 5 });
    expect(claim).toHaveBeenCalledExactlyOnceWith(2, 1, 10);
    expect(stage).toHaveBeenCalledExactlyOnceWith(77, 3, 10, 5, 5, FUSION_SERIAL);
    expect(Array.from(new Uint8Array(fixture.backing, SLOT_PTR, 3))).toEqual([4, 8, 12]);
    expect(ordinary).not.toHaveBeenCalled();
    try {
      send(realm, { kind: "fusion-prepare", id: 32, viewport: 2, generation: 1,
        back: FUSION_BACK, front: { series: owner.series, residencyId: 0, claim: FUSION_SERIAL } });
      await until(() => initialize.mock.calls.length === 1 ? true : undefined, "fusion decoder initialization");
      expect(latestReply(32, "status")).toBeUndefined();
      expect(latestReply(32, "fusionPrepared")).toBeUndefined();
      expect(prepare).toHaveBeenCalledTimes(1);
      finish();
      expect(await waitReply(32, "fusionPrepared")).toEqual({ kind: "fusionPrepared", id: 32, ok: true,
        viewport: 2, generation: 1, serial: FUSION_SERIAL, back: FUSION_BACK, front: FUSION_FRONT });
      expect(prepare).toHaveBeenCalledTimes(2);
      expect(stage).toHaveBeenCalledTimes(1);
    } finally {
      finish();
      vi.doUnmock(decodeUrl);
    }
    prepare.mockImplementationOnce((request, reply) => {
      expect(request.byteLength).toBe(40);
      expect(request.getBigUint64(24, true)).toBe(FUSION_SERIAL - 1n);
      expect(request.getBigUint64(32, true)).toBe(0n);
      writeFusionTicket(reply);
      return true;
    });
    send(realm, { kind: "fusion-prepare", id: 45, viewport: 2, generation: 1,
      back: { ...FUSION_BACK, residencyId: 0, claim: FUSION_SERIAL - 1n }, front: FUSION_FRONT });
    expect(await waitReply(45, "fusionPrepared")).toMatchObject({ ok: true, back: FUSION_BACK, front: FUSION_FRONT });
  });

  it("refuses stale local writes before byte allocation and still forwards the old lease for cleanup", async () => {
    const claim = vi.fn(() => FUSION_SERIAL);
    const stage = vi.fn(() => 1);
    let removed = false;
    const cancel = vi.fn((viewport: number, generation: number, series: number, serial: bigint) => {
      if (removed || viewport !== 2 || generation !== 1 || series !== 10 || serial !== FUSION_SERIAL) return false;
      removed = true;
      return true;
    });
    const fixture = makeGlue({ volume_fusion_claim_local: claim, volume_fusion_stage_local: stage,
      volume_fusion_cancel_local: cancel });
    const realm = await bindCell(fixture);
    const owner = { viewport: 2, generation: 1, series: 10 };
    send(realm, { kind: "fusion-local-claim", id: 33, ...owner });
    expect(await waitReply(33, "status")).toMatchObject({ ok: true, claim: FUSION_SERIAL });
    send(realm, { kind: "stage", id: 34, viewport: 2, generation: 2 });
    expect(await waitReply(34, "status")).toMatchObject({ ok: true, generation: 2 });
    send(realm, { kind: "fusion-local-bytes", id: 35, ...owner, claim: FUSION_SERIAL,
      index: 0, buffer: new ArrayBuffer(4) });
    expect(await waitReply(35, "status")).toMatchObject({ ok: false, name: "InvalidValue", generation: 2 });
    expect(stage).not.toHaveBeenCalled();
    expect(fixture.calls.some((call) => call.startsWith("volume_alloc:"))).toBe(false);
    for (const [id, token, removed] of [[36, FUSION_SERIAL + 1n, false], [37, FUSION_SERIAL, true],
      [38, FUSION_SERIAL, false]] as const) {
      send(realm, { kind: "fusion-local-cancel", id, ...owner, claim: token });
      expect(await waitReply(id, "status")).toEqual({ kind: "status", id, ok: true, ...owner, claim: token, removed });
    }
    expect(cancel.mock.calls).toEqual([[2, 1, 10, FUSION_SERIAL + 1n], [2, 1, 10, FUSION_SERIAL],
      [2, 1, 10, FUSION_SERIAL]]);
  });

  it("preserves named local stage refusal, releases the bulk ticket and rejects invalid optional claims", async () => {
    const claim = vi.fn(() => 0n);
    const stage = vi.fn(() => 0);
    const prepare = vi.fn(() => true);
    const fixture = makeGlue({ volume_fusion_claim_local: claim, volume_fusion_stage_local: stage,
      volume_fusion_prepare: prepare });
    const realm = await bindCell(fixture);
    const owner = { viewport: 2, generation: 1, series: 10 };
    fixture.setRefusal(31);
    send(realm, { kind: "fusion-local-claim", id: 39, ...owner });
    expect(await waitReply(39, "status")).toMatchObject({ ok: false, code: 31, name: "wrong-residency" });
    fixture.setRefusal(82);
    const bytes = { kind: "fusion-local-bytes", ...owner, index: 0, buffer: new ArrayBuffer(4) };
    send(realm, { ...bytes, id: 40, claim: FUSION_SERIAL });
    expect(await waitReply(40, "status")).toMatchObject({ ok: false, code: 82, name: "fusion-budget" });
    expect(fixture.calls).toContain("volume_release_bulk:77");
    const pair = { kind: "fusion-prepare", viewport: 2, generation: 1, back: FUSION_BACK };
    const invalid = [
      { ...bytes, id: 41, claim: 0n },
      { ...bytes, id: 42, claim: 1n << 64n },
      { ...pair, id: 43, front: { ...FUSION_FRONT, claim: FUSION_SERIAL } },
      { ...pair, id: 44, front: { ...FUSION_FRONT, residencyId: 0, claim: Number(FUSION_SERIAL) } },
    ];
    for (const request of invalid) {
      send(realm, request);
      expect(await waitReply(request.id, "status")).toMatchObject({ ok: false, name: "InvalidValue" });
    }
    expect(stage).toHaveBeenCalledTimes(1);
    expect(prepare).not.toHaveBeenCalled();
  });

  it("preserves named native refusals, rejects unmatched success and never promotes a stale release", async () => {
    let result = 82;
    const draw = vi.fn((_request: DataView, reply: DataView) => {
      writeFusionFacts(reply, FUSION_SERIAL - 1n);
      reply.setUint32(0, result, true);
      return true;
    });
    const prepare = vi.fn((_request: DataView, reply: DataView) => {
      reply.setUint32(0, 77, true);
      return true;
    });
    const release = vi.fn(() => false);
    const realm = await bindCell(makeGlue({ volume_fusion_prepare: prepare, volume_fusion_draw: draw,
      volume_fusion_release: release, volume_residency: fusionResidency }));
    send(realm, { kind: "fusion-prepare", id: 20, viewport: 2, generation: 1, back: FUSION_BACK, front: FUSION_FRONT });
    expect(await waitReply(20, "status")).toMatchObject({ ok: false, code: 77, name: "fusion-frame-mismatch" });
    send(realm, { ...fusionRunningRequest(), id: 21 });
    expect(await waitReply(21, "status")).toMatchObject({ ok: false, code: 82, name: "fusion-budget" });
    result = 0;
    send(realm, { ...fusionRunningRequest(), id: 22 });
    expect(await waitReply(22, "status")).toMatchObject({ ok: false, code: 80, name: "fusion-not-presented" });
    expect(latestReply(22, "fusionFacts")).toBeUndefined();
    send(realm, { kind: "fusion-release", id: 23, viewport: 2, generation: 1, serial: FUSION_SERIAL });
    expect(await waitReply(23, "status")).toMatchObject({ ok: false, code: 78, name: "fusion-stale" });
  });

  it("refuses missing readiness or impossible absence counts for the exact matched draw", async () => {
    const draw = vi.fn((_request: DataView, reply: DataView) => {
      writeFusionFacts(reply);
      return true;
    });
    const realm = await bindCell(makeGlue({ volume_fusion_draw: draw, volume_residency: fusionResidency }));
    for (const [id, alter] of [
      [80, (reply: DataView) => reply.setUint32(60, 0, true)],
      [81, (reply: DataView) => reply.setUint32(60, 2, true)],
      [82, (reply: DataView) => reply.setBigUint64(64, 1537n, true)],
      [83, (reply: DataView) => reply.setBigUint64(72, 0xffff_ffff_ffff_ffffn, true)],
    ] as const) {
      draw.mockImplementationOnce((_request, reply) => {
        writeFusionFacts(reply);
        alter(reply);
        return true;
      });
      send(realm, { ...fusionRunningRequest(), id });
      expect(await waitReply(id, "status")).toMatchObject({ ok: false, code: 80, name: "fusion-not-presented" });
      expect(latestReply(id, "fusionFacts")).toBeUndefined();
    }
    send(realm, { ...fusionRunningRequest(), id: 84 });
    expect(await waitReply(84, "fusionFacts")).toMatchObject({
      ok: true, ready: true, absentBack: 3, absentFront: 1536,
    });
  });

  it("reuses fixed views and refuses a skipped write instead of recycling the last applied facts", async () => {
    const draw = vi.fn((_request: DataView, reply: DataView) => {
      writeFusionFacts(reply);
      return true;
    });
    const realm = await bindCell(makeGlue({ volume_fusion_draw: draw, volume_residency: fusionResidency }));
    send(realm, { ...fusionRunningRequest(), id: 24 });
    expect(await waitReply(24, "fusionFacts")).toMatchObject({ ok: true, width: 48 });
    draw.mockImplementationOnce(() => true);
    send(realm, { ...fusionRunningRequest(), id: 25 });
    expect(await waitReply(25, "status")).toMatchObject({ ok: false, code: 80, name: "fusion-not-presented" });
    expect(draw.mock.calls[1]?.[0]).toBe(draw.mock.calls[0]?.[0]);
    expect(draw.mock.calls[1]?.[1]).toBe(draw.mock.calls[0]?.[1]);
    draw.mockImplementationOnce(() => false);
    send(realm, { ...fusionRunningRequest(), id: 26 });
    expect(await waitReply(26, "status")).toMatchObject({ ok: false, code: 81, name: "fusion-unavailable" });
  });
});

describe("the volume worker's message contract, F-203 slice D", () => {
  it("refuses an unknown own key the F-230 way and an unknown kind by name", async () => {
    const fixture = makeGlue();
    const realm = await boot(fixture);
    send(realm, { kind: "stage", id: 3, viewport: 2, canvas: new OffscreenCanvas(1, 1), width: 1, height: 1, dpr: 1, generation: 1, extra: 1 });
    const unknown = await waitReply(3, "status");
    expect(unknown.ok).toBe(false);
    expect(unknown.code).toBe("UnknownOption");
    send(realm, { kind: "reslice", id: 4 });
    const kind = await waitReply(4, "status");
    expect(kind.ok).toBe(false);
    expect(kind.code).toBe("InvalidOptions");
    expect(fixture.calls).toEqual([]);
  });

  it("binds the cell's canvas once through one lazy instance and replies the surface", async () => {
    const fixture = makeGlue();
    const realm = await bindCell(fixture);
    const reply = await waitReply(1, "status");
    expect(reply).toMatchObject({ ok: true, viewport: 2, generation: 1, gpu: 1 });
    expect(fixture.inits()).toBe(1);
    expect(fixture.calls).toEqual([
      "install_panic_hook",
      "panic_record_ptr",
      "panic_record_len",
      "attachVolumeCanvas:2:8:4:1",
    ]);
    send(realm, stageMessage({ id: 5, viewport: 2 }));
    const again = await waitReply(5, "status");
    expect(again.ok).toBe(false);
    expect(again.code).toBe("InvalidOptions");
    expect(fixture.calls.filter((call) => call.startsWith("attachVolumeCanvas"))).toHaveLength(1);
  });

  it("refuses the ninth cell by name before any bind", async () => {
    const fixture = makeGlue();
    const realm = await boot(fixture);
    for (let viewport = 0; viewport < CAPACITY; viewport += 1) {
      send(realm, stageMessage({ id: viewport + 1, viewport }));
      const reply = await waitReply(viewport + 1, "status");
      expect(reply.ok).toBe(true);
    }
    expect(fixture.calls.filter((call) => call.startsWith("attachVolumeCanvas"))).toHaveLength(CAPACITY);
    send(realm, stageMessage({ id: 40, viewport: CAPACITY }));
    const ninth = await waitReply(40, "status");
    expect(ninth.ok).toBe(false);
    expect(ninth.name).toBe("capacity");
    expect(fixture.calls.filter((call) => call.startsWith("attachVolumeCanvas"))).toHaveLength(CAPACITY);
  });

  it("stages bytes through the landed writeVolumeInstance over the volume exports", async () => {
    const fixture = makeGlue();
    const realm = await boot(fixture);
    send(realm, stageMessage({ id: 1, viewport: 2 }));
    await waitReply(1, "status");
    const buffer = new Uint8Array([11, 22, 33, 44]).buffer;
    send(realm, {
      kind: "bytes", id: 6, generation: 1, series: SERIES, viewport: 2,
      index: 5, responseKind: 0, buffer,
    });
    const reply = await waitReply(6, "status");
    expect(reply).toMatchObject({ ok: true, series: SERIES, index: 5, generation: 1 });
    expect(fixture.calls).toContain(`volume_alloc:4`);
    expect(fixture.calls).toContain("volume_bulk_ticket");
    expect(fixture.calls).toContain(`volume_stage:77:4:${SERIES}:5:5:0:`);
    expect(fixture.calls).not.toContain("volume_release_bulk:77");
    const written = Array.from(new Uint8Array(fixture.backing, SLOT_PTR, 4));
    expect(written).toEqual([11, 22, 33, 44]);
  });

  it("checks the sending cell's generation on bytes before the call", async () => {
    // S2: the bytes message's generation is its sending cell's, validated
    // for that cell before the call and never for the series' other cells.
    const fixture = makeGlue();
    const realm = await boot(fixture);
    send(realm, stageMessage({ id: 1, viewport: 2 }));
    await waitReply(1, "status");
    const buffer = new Uint8Array([1, 2]).buffer;
    send(realm, {
      kind: "bytes", id: 30, generation: 99, series: SERIES, viewport: 2,
      index: 0, responseKind: 0, buffer,
    });
    const stale = await waitReply(30, "status");
    expect(stale.ok).toBe(false);
    expect(stale.code).toBe("InvalidValue");
    expect(fixture.calls.filter((call) => call.startsWith("volume_stage"))).toHaveLength(0);
  });

  it("stages a multipart body with its boundary", async () => {
    const fixture = makeGlue();
    const realm = await boot(fixture);
    const buffer = new Uint8Array([1, 2]).buffer;
    send(realm, stageMessage({ id: 1, viewport: 2 }));
    await waitReply(1, "status");
    send(realm, {
      kind: "bytes", id: 7, generation: 1, series: SERIES, viewport: 2,
      index: 0, responseKind: 1, boundary: "sep", buffer,
    });
    const reply = await waitReply(7, "status");
    expect(reply.ok).toBe(true);
    expect(fixture.calls).toContain(`volume_stage:77:2:${SERIES}:0:0:1:sep`);
  });

  it("stages remote bytes with all requested UIDs and discards only the named cohort", async () => {
    const staged = vi.fn(() => 1);
    const discarded = vi.fn(() => 1);
    const fixture = makeGlue({ volume_stage_remote: staged, volume_discard_remote_stage: discarded });
    const realm = await boot(fixture);
    send(realm, {
      kind: "remote-bytes", id: 71, series: SERIES, index: 2,
      boundary: "remote-boundary", buffer: new Uint8Array([4, 5, 6]).buffer,
      expected: ["2.25.20301", "2.25.20302", "2.25.203.2"],
    });
    expect(await waitReply(71, "status")).toMatchObject({ ok: true, series: SERIES, index: 2 });
    expect(staged).toHaveBeenCalledExactlyOnceWith(
      77, 3, SERIES, 2, 2, "remote-boundary", "2.25.20301\n2.25.20302\n2.25.203.2",
    );
    expect(Array.from(new Uint8Array(fixture.backing, SLOT_PTR, 3))).toEqual([4, 5, 6]);
    send(realm, { kind: "remote-discard", id: 72, series: SERIES });
    expect(await waitReply(72, "status")).toMatchObject({ ok: true, series: SERIES, removed: 1 });
    expect(discarded).toHaveBeenCalledExactlyOnceWith(SERIES);
    expect(fixture.calls.some(call => call.startsWith("volume_release:"))).toBe(false);
  });

  it("names remote staging budget refusal and releases the unconsumed ticket", async () => {
    const fixture = makeGlue({ volume_stage_remote: () => 0 });
    fixture.setRefusal(69);
    const realm = await boot(fixture);
    send(realm, {
      kind: "remote-bytes", id: 73, series: SERIES, index: 2,
      boundary: "remote-boundary", buffer: new Uint8Array([4, 5, 6]).buffer,
      expected: ["2.25.20301", "2.25.20302", "2.25.203.2"],
    });
    expect(await waitReply(73, "status")).toMatchObject({ ok: false, code: 69, name: "remote-stage-budget" });
    expect(fixture.calls).toContain("volume_release_bulk:77");
  });

  it("answers a refused stage by its code and releases the captured ticket", async () => {
    const fixture = makeGlue({
      volume_stage: () => 0,
    });
    const realm = await boot(fixture);
    send(realm, stageMessage({ id: 1, viewport: 2 }));
    await waitReply(1, "status");
    const buffer = new Uint8Array([1, 2]).buffer;
    send(realm, {
      kind: "bytes", id: 8, generation: 1, series: SERIES, viewport: 2,
      index: 0, responseKind: 0, buffer,
    });
    const refused = await waitReply(8, "status");
    expect(refused.code).toBe("CommitRefused");
    expect(fixture.calls).toContain("volume_release_bulk:77");
  });

  it("constructs one series' residency and answers the residency id, extents and generation", async () => {
    const fixture = makeGlue();
    const realm = await bindCell(fixture);
    send(realm, { kind: "construct", id: 9, generation: 1, series: SERIES, viewport: 2 });
    const reply = await waitReply(9, "status");
    expect(reply).toMatchObject({
      ok: true, series: SERIES, viewport: 2, residencyId: RESIDENCY,
      extents: [4, 3, 3], generation: 1,
    });
    expect(fixture.calls).toContain(`volume_construct:${SERIES}:2`);
  });

  it.each([true, false])("keeps pending codec initialization inside the volume worker (%s)", async (available) => {
    const attempts: Array<[number, number]> = [];
    const fixture = makeGlue({
      volume_construct: (series: number, viewport: number) => {
        attempts.push([series, viewport]);
        fixture.setRefusal(attempts.length <= (available ? 1 : 2) ? 96 : 0);
        return attempts.length <= (available ? 1 : 2) ? 0 : RESIDENCY;
      },
    });
    const realm = await bindCell(fixture);
    let finish: (value: boolean) => void = () => {};
    const gate = new Promise<boolean>((resolve) => { finish = resolve; });
    const initialize = vi.fn()
      .mockImplementationOnce(async () => {
        if (!await gate) throw new Error("fixture startup failure");
      })
      .mockResolvedValue(undefined);
    const decodeUrl = "/lib/ocelli-wasm-decode/ocelli_wasm.js";
    vi.doMock(decodeUrl, () => ({
      default: initialize,
      volumeCodecAvailable: () => true,
      beginVolumeFrame: () => true,
      appendVolumeFragment: () => true,
      decodeVolumeFrame: () => true,
      copyVolumeFrame: () => true,
      discardVolumeFrame: () => {},
    }));
    try {
      send(realm, { kind: "construct", id: 9, generation: 1, series: SERIES, viewport: 2 });
      await until(() => initialize.mock.calls.length === 1 ? true : undefined, "decoder initialization");
      expect(latestReply(9, "status")).toBeUndefined();
      expect(attempts).toEqual([[SERIES, 2]]);
      finish(available);
      const reply = await waitReply(9, "status");
      if (available) {
        expect(reply).toMatchObject({ ok: true, residencyId: RESIDENCY, generation: 1 });
        expect(attempts).toEqual([[SERIES, 2], [SERIES, 2]]);
      } else {
        expect(reply).toMatchObject({ ok: false, name: "decode" });
        expect(attempts).toEqual([[SERIES, 2]]);
        send(realm, { kind: "construct", id: 10, generation: 1, series: SERIES, viewport: 2 });
        expect(await waitReply(10, "status")).toMatchObject({ ok: true, residencyId: RESIDENCY, generation: 1 });
        expect(initialize).toHaveBeenCalledTimes(2);
        expect(attempts).toEqual([[SERIES, 2], [SERIES, 2], [SERIES, 2]]);
      }
    } finally {
      finish(false);
      vi.doUnmock(decodeUrl);
    }
  });

  it("stages an exact SEG selection and returns its accepted revision", async () => {
    const fixture: GlueFixture = makeGlue({
      volume_construct_seg_sources: (series: number, viewport: number) => {
        fixture.calls.push(`volume_construct_seg_sources:${series}:${viewport}`);
        return RESIDENCY;
      },
      volume_change_segmentation: (...fields: [number, number, number, number, number, number]) => {
        fixture.calls.push(`volume_change_segmentation:${fields.join(":")}`);
        return fields[2] + 1;
      },
    });
    const realm = await bindCell(fixture);
    send(realm, {
      kind: "construct", id: 9, generation: 1, series: SERIES, viewport: 2, segSources: true,
    });
    expect(await waitReply(9, "status")).toMatchObject({ ok: true, residencyId: RESIDENCY });
    expect(fixture.calls).toContain(`volume_construct_seg_sources:${SERIES}:2`);
    const selection = {
      kind: "seg-selection", generation: 1, series: SERIES, viewport: 2,
      residencyId: RESIDENCY, expectedRevision: 0, style: 3,
      buffer: new Uint8Array([1, 2, 3]).buffer,
    };
    send(realm, { ...selection, id: 10 });
    expect(await waitReply(10, "status")).toMatchObject({
      ok: true, residencyId: RESIDENCY, generation: 1, segRevision: 1,
    });
    expect(fixture.calls).toContain("volume_change_segmentation:2:7:0:77:3:3");
    expect(Array.from(new Uint8Array(fixture.backing, SLOT_PTR, 3))).toEqual([1, 2, 3]);
    send(realm, { ...selection, id: 11, residencyId: 8 });
    expect(await waitReply(11, "status")).toMatchObject({ ok: false, name: "wrong-residency" });
    send(realm, { ...selection, id: 12, generation: 2 });
    expect(await waitReply(12, "status")).toMatchObject({ ok: false, code: "InvalidValue" });
    expect(fixture.calls.filter((call) => call.startsWith("volume_alloc_segmentation:"))).toEqual([
      "volume_alloc_segmentation:2:7:0:3:3",
    ]);
    expect(fixture.calls).not.toContain("volume_alloc:3");
    send(realm, { ...selection, id: 13, style: 0, expectedRevision: 1, buffer: undefined });
    expect(await waitReply(13, "status")).toMatchObject({ ok: true, segRevision: 2 });
    expect(fixture.calls).toContain("volume_change_segmentation:2:7:1:0:0:0");
  });

  it("binds a remote overlay to the worker's exact cell and staged DICOMweb instance", async () => {
    const local = vi.fn(() => 1);
    const remote = vi.fn(() => 1);
    const fixture = makeGlue({
      volume_change_segmentation: local,
      volume_change_remote_segmentation: remote,
    });
    const realm = await bindCell(fixture);
    const expected = ["2.25.301", "2.25.301.1", "2.25.301.1.1"];
    const request = {
      kind: "seg-selection", id: 93, viewport: 2, series: SERIES, generation: 1,
      residencyId: RESIDENCY, expectedRevision: 0, style: 2,
      buffer: new Uint8Array([2, 4, 8]).buffer,
      remote: { boundary: "fixture", expected },
    };
    send(realm, request);
    expect(await waitReply(93, "status")).toMatchObject({ ok: true, residencyId: RESIDENCY, segRevision: 1 });
    expect(remote).toHaveBeenCalledExactlyOnceWith(2, RESIDENCY, 0, 77, 3, 2, ["fixture", ...expected].join("\n"));
    expect(local).not.toHaveBeenCalled();
    expect(Array.from(new Uint8Array(fixture.backing, SLOT_PTR, 3))).toEqual([2, 4, 8]);
    send(realm, { ...request, id: 94, expectedRevision: 1, residencyId: 8 });
    expect(await waitReply(94, "status")).toMatchObject({ ok: false, name: "wrong-residency" });
    expect(remote).toHaveBeenCalledTimes(1);
  });

  it("returns the allocation refusal and keeps the accepted solid selection", async () => {
    let refuseAllocation = false;
    const fixture: GlueFixture = makeGlue({
      volume_alloc_segmentation: (
        viewport: number, handle: number, revision: number, style: number, len: number,
      ) => {
        fixture.calls.push(`overlay-alloc:${viewport}:${handle}:${revision}:${style}:${len}`);
        fixture.setRefusal(refuseAllocation ? 88 : 0);
        return refuseAllocation ? 0 : SLOT_PTR;
      },
      volume_change_segmentation: (
        _viewport: number, _handle: number, revision: number,
      ) => {
        fixture.calls.push(`overlay-change:${revision}`);
        return revision + 1;
      },
      volume_move_solid_surface: (_viewport: number, _handle: number, revision: number) => {
        fixture.calls.push(`overlay-camera:${revision}`);
        return revision === 1;
      },
      volume_solid_surface_scale: () => 0.125,
    });
    const realm = await bindCell(fixture);
    const identity = { viewport: 2, generation: 1, series: SERIES, residencyId: RESIDENCY };
    const select = (id: number, expectedRevision: number) => send(realm, {
      ...identity, kind: "seg-selection", id, expectedRevision, style: 4,
      buffer: new Uint8Array([1, 2, 3]).buffer,
    });
    select(20, 0);
    expect(await waitReply(20, "status")).toMatchObject({ ok: true, segRevision: 1 });
    refuseAllocation = true;
    select(21, 1);
    expect(await waitReply(21, "status")).toMatchObject({
      ok: false, code: 88, name: "seg-budget", residencyId: RESIDENCY,
    });
    expect(fixture.calls.filter((call) => call.startsWith("overlay-change:"))).toEqual(["overlay-change:0"]);
    expect(fixture.calls.filter((call) => call === "volume_bulk_ticket")).toHaveLength(1);
    expect(fixture.calls).not.toContain("volume_release_bulk:77");
    send(realm, {
      ...identity, kind: "solid-camera", id: 22, expectedRevision: 1,
      azimuthDeg: 180, elevationDeg: 0, panXmm: 0, panYmm: 0, zoom: 1,
    });
    expect(await waitReply(22, "status")).toMatchObject({ ok: true, segRevision: 1 });
    expect(fixture.calls).toContain("overlay-camera:1");
    refuseAllocation = false;
    select(23, 1);
    expect(await waitReply(23, "status")).toMatchObject({ ok: true, segRevision: 2 });
    expect(fixture.calls.filter((call) => call.startsWith("overlay-alloc:"))).toEqual([
      "overlay-alloc:2:7:0:4:3", "overlay-alloc:2:7:1:4:3", "overlay-alloc:2:7:1:4:3",
    ]);
    expect(fixture.calls).not.toContain("volume_alloc:3");
  });

  it("checks solid camera and resize identity before entering the native publication", async () => {
    const fixture = makeGlue({
      volume_move_solid_surface: (viewport: number, handle: number, revision: number, inputs: Float64Array) => {
        fixture.calls.push(`solid-camera:${viewport}:${handle}:${revision}:${inputs.join(":")}`);
        return revision === 5;
      },
      volume_resize_solid_surface: (
        viewport: number, handle: number, revision: number, _canvas: OffscreenCanvas,
        width: number, height: number, dpr: number,
      ) => {
        fixture.calls.push(`solid-resize:${viewport}:${handle}:${revision}:${width}:${height}:${dpr}`);
        return revision === 5;
      },
      volume_solid_surface_scale: () => 0.125,
    });
    fixture.setRefusal(93);
    const realm = await bindCell(fixture);
    const identity = { viewport: 2, generation: 1, series: SERIES, residencyId: RESIDENCY, expectedRevision: 5 };
    const camera = { kind: "solid-camera", azimuthDeg: 180, elevationDeg: 5, panXmm: 1, panYmm: 2, zoom: 1.5 };
    const resize = { kind: "solid-resize", width: 450, height: 200, dpr: 2 };
    send(realm, { ...identity, ...camera, id: 8, generation: 2 });
    expect(await waitReply(8, "status")).toMatchObject({ ok: false, code: "InvalidValue" });
    send(realm, { ...identity, ...resize, id: 9, residencyId: 8 });
    expect(await waitReply(9, "status")).toMatchObject({ ok: false, name: "wrong-residency" });
    expect(fixture.calls.filter((call) => call.startsWith("solid-"))).toHaveLength(0);
    send(realm, { ...identity, ...camera, id: 10, expectedRevision: 4 });
    expect(await waitReply(10, "status")).toMatchObject({ ok: false, name: "seg-revision" });
    send(realm, { ...identity, ...camera, id: 11 });
    expect(await waitReply(11, "status")).toMatchObject({ ok: true, segRevision: 5, millimetresPerPixel: 0.125 });
    send(realm, { ...identity, ...resize, id: 12 });
    expect(await waitReply(12, "status")).toMatchObject({ ok: true, segRevision: 5, millimetresPerPixel: 0.125 });
    expect(fixture.calls.filter((call) => call.startsWith("solid-"))).toEqual([
      "solid-camera:2:7:4:180:5:1:2:1.5",
      "solid-camera:2:7:5:180:5:1:2:1.5",
      "solid-resize:2:7:5:450:200:2",
    ]);
  });

  it.each([true, false])("checks the solid recovery publication before retrying the camera (%s)", async (restored) => {
    let recovering = false;
    const fixture = makeGlue({
      volume_change_segmentation: () => 5,
      volume_move_solid_surface: () => {
        fixture.calls.push("solid-camera");
        fixture.setRefusal(32);
        return recovering;
      },
      volume_solid_surface_scale: () => !recovering || restored ? 0.125 : 0,
      volumeRecover: async () => {
        fixture.calls.push("recover");
        recovering = true;
        return 1;
      },
    });
    const realm = await bindCell(fixture);
    const identity = { viewport: 2, generation: 1, series: SERIES, residencyId: RESIDENCY, expectedRevision: 4 };
    send(realm, { ...identity, kind: "seg-selection", id: 8, style: 4, buffer: new Uint8Array([1, 2, 3]).buffer });
    expect(await waitReply(8, "status")).toMatchObject({ ok: true, segRevision: 5, millimetresPerPixel: 0.125 });
    send(realm, {
      ...identity, kind: "solid-camera", id: 9, expectedRevision: 5,
      azimuthDeg: 180, elevationDeg: 0, panXmm: 0, panYmm: 0, zoom: 1,
    });
    const reply = await waitReply(9, "status");
    const outcome = fixture.calls.filter((call) => call === "solid-camera" || call === "recover");
    if (restored) {
      expect(outcome).toEqual(["solid-camera", "recover", "solid-camera"]);
      expect(reply).toMatchObject({ ok: true, segRevision: 5, millimetresPerPixel: 0.125 });
    } else {
      expect(outcome).toEqual(["solid-camera", "recover"]);
      expect(reply).toMatchObject({ ok: false, name: "device-lost" });
      expect(latestEntry((message) => message.kind === "solid-fallback")?.message).toMatchObject({
        viewport: 2, generation: 1, series: SERIES, residencyId: RESIDENCY, segRevision: 5,
      });
    }
  });

  it.each([[93, "seg-revision"], [94, "seg-contour"], [95, "seg-surface"]])(
    "preserves native overlay refusal %d while releasing the captured ticket", async (code, name) => {
    const fixture = makeGlue({ volume_change_segmentation: () => 0 });
    fixture.setRefusal(code);
    const realm = await bindCell(fixture);
    send(realm, {
      kind: "seg-selection", id: 9, generation: 1, series: SERIES, viewport: 2,
      residencyId: RESIDENCY, expectedRevision: 5, style: 1,
      buffer: new Uint8Array([1, 2, 3]).buffer,
    });
    expect(await waitReply(9, "status")).toMatchObject({
      ok: false, code, name, generation: 1, residencyId: RESIDENCY,
    });
    expect(fixture.calls).toContain("volume_release_bulk:77");
    },
  );

  it("answers a refused construct by the code the failed call recorded", async () => {
    const fixture = makeGlue({
      volume_construct: () => 0,
    });
    fixture.setRefusal(8);
    fixture.nextRing(ringBytes([
      { kind: 3, viewport: 2, payload: refusedPayload(0, 8) },
    ]));
    const realm = await bindCell(fixture);
    send(realm, { kind: "construct", id: 10, generation: 1, series: SERIES, viewport: 2 });
    const refused = await waitReply(10, "status");
    expect(refused).toMatchObject({ ok: false, code: 8, name: "too-few-slices", residencyId: 0, viewport: 2 });
    // The refused event rides the frame's one drain, S3, not the reply.
    send(realm, { kind: "status", id: 31 });
    const events = await until(
      () => latestEntry((message) => message.kind === "events")?.message,
      "the forwarded ring events",
    );
    const list = events.events as Array<Record<string, unknown>>;
    expect(list).toHaveLength(1);
    expect(list[0]).toMatchObject({ kind: "refused", viewport: 2, seq: 1, residency: 0, code: 8 });
  });

  it("forwards a presented event's drawn plane, D2", async () => {
    const fixture = makeGlue();
    // The payload `push_presented` writes, D2's lead ruling after slice D
    // review pass 7: the residency id at 0..8, the mode at 8..12, the
    // still index as an f64 at 12..20 and the two oblique angles as f32s
    // at 20..24 and 24..28, all little endian. F-253 slice 3b adds the
    // drawn slab's thickness as an f32 at 28..32, the staged span, never
    // the requested thickness, and 0.0 when the draw names no slab. The
    // stamp is the angle row's own commit, the oblique plane at index 16
    // turned 30 degrees against horizontal and 15 against vertical, and
    // the slab it staged spans 4.0 mm.
    const payload = new Uint8Array(32);
    const view = new DataView(payload.buffer);
    view.setBigUint64(0, BigInt(RESIDENCY), true);
    view.setUint32(8, 4, true);
    view.setFloat64(12, 16, true);
    view.setFloat32(20, -30, true);
    view.setFloat32(24, 15, true);
    view.setFloat32(28, 4, true);
    fixture.nextRing(ringBytes([{ kind: 6, viewport: 2, payload }]));
    const realm = await bindCell(fixture);
    send(realm, { kind: "status", id: 31 });
    const events = await until(
      () => latestEntry((message) => message.kind === "events")?.message,
      "the forwarded ring events",
    );
    const list = events.events as Array<Record<string, unknown>>;
    expect(list).toHaveLength(1);
    expect(list[0]).toMatchObject({
      kind: "presented", viewport: 2, residency: RESIDENCY,
      mode: 4, index: 16, horizontal: -30, vertical: 15,
      slabThickness: 4,
    });
  });

  it("discards a volume capture superseded during encoder loading", async () => {
    const encoderUrl = "/lib/rendered-capture.js";
    const blob = new Blob(["synthetic document"], { type: "application/dicom" });
    const encodeRenderedCanvas = vi.fn(() => ({ ok: true, name: "capture-2.25.1.dcm", blob }));
    let markRequested = () => {};
    let finishLoading = () => {};
    const requested = new Promise<void>((resolve) => { markRequested = resolve; });
    const loading = new Promise<void>((resolve) => { finishLoading = resolve; });
    vi.doMock(encoderUrl, async () => {
      markRequested();
      await loading;
      return { encodeRenderedCanvas };
    });
    const source = vi.fn(() => '{"sourceStudy":"2.25.1"}');
    const fixture = makeGlue({ volume_capture_provenance: source });
    try {
      const realm = await bindCell(fixture);
      const base = { viewport: 2, generation: 1, series: SERIES };
      send(realm, { kind: "plane", id: 2, mode: 0, index: 0, horizontal: 0, vertical: 0, ...base });
      await waitReply(2, "facts");
      const payload = new Uint8Array(32);
      new DataView(payload.buffer).setBigUint64(0, BigInt(RESIDENCY), true);
      fixture.nextRing(ringBytes([{ kind: 6, viewport: 2, payload }]));
      send(realm, { kind: "status", id: 8 });
      await until(() => latestEntry((reply) => reply.kind === "events"), "presented source");
      send(realm, { kind: "capture", id: 3, revision: 2, view: 0, ...base });
      await requested;
      send(realm, { kind: "plane", id: 4, mode: 0, index: 1, horizontal: 0, vertical: 0, ...base });
      await waitReply(4, "facts");
      fixture.nextRing(ringBytes([{ kind: 6, viewport: 2, payload }]));
      send(realm, { kind: "status", id: 5 });
      await until(() => fixture.calls.filter((call) => call === "volume_drain_events").length === 2 ? true : undefined,
        "second publication");
      finishLoading();

      expect(await waitReply(3, "capture")).toMatchObject({ ok: false, name: "capture-superseded" });
      expect(source).not.toHaveBeenCalled();
      expect(encodeRenderedCanvas).not.toHaveBeenCalled();
      send(realm, { kind: "capture", id: 6, revision: 4, view: 0, ...base });
      expect(await waitReply(6, "capture")).toMatchObject({
        ok: true, publication: 2, revision: 4, residencyId: RESIDENCY, viewport: 2,
        width: 8, height: 4, blob,
      });
      expect(latestEntry((reply) => reply.id === 6)?.transfer).toEqual([]);
      expect(source).toHaveBeenCalledExactlyOnceWith(RESIDENCY, 2, 0);
      expect(encodeRenderedCanvas).toHaveBeenCalledTimes(1);
    } finally {
      finishLoading();
      vi.doUnmock(encoderUrl);
    }
  });

  it("fences an earlier Ray capture and counts only presented appearance changes", async () => {
    const encoderUrl = "/lib/rendered-capture.js";
    const blob = new Blob(["synthetic document"], { type: "application/dicom" });
    const encodeRenderedCanvas = vi.fn(() => ({ ok: true, name: "capture-2.25.1.dcm", blob }));
    let markRequested = () => {};
    let finishLoading = () => {};
    const requested = new Promise<void>((resolve) => { markRequested = resolve; });
    const loading = new Promise<void>((resolve) => { finishLoading = resolve; });
    vi.doMock(encoderUrl, async () => {
      markRequested();
      await loading;
      return { encodeRenderedCanvas };
    });
    const source = vi.fn(() => '{"sourceStudy":"2.25.1"}');
    const draw = (_input: DataView, reply: DataView) => {
      reply.setBigUint64(4, BigInt(RESIDENCY), true);
      reply.setFloat64(44, 1, true);
      [8, 4, 1, 1].forEach((value, lane) => reply.setUint32(52 + lane * 4, value, true));
      reply.setFloat64(68, 0.5, true);
      reply.setBigUint64(84, 1n, true);
      return true;
    };
    let presented = true;
    const recover = vi.fn(async () => 1);
    const apply = vi.fn((_input: DataView, reply: DataView) => {
      reply.setUint32(4, RESIDENCY, true);
      reply.setUint32(8, 1, true);
      reply.setFloat32(16, 1, true);
      reply.setUint32(28, Number(presented), true);
      reply.setBigUint64(64, 2n, true);
      return true;
    });
    try {
      const realm = await bindCell(makeGlue({
        volume_draw_rays: draw,
        volume_ray_appearance: apply,
        volume_capture_provenance: source,
        volumeRecover: recover,
      }));
      const base = { viewport: 2, generation: 1, series: SERIES };
      send(realm, { kind: "ray", id: 2, azimuthDeg: 0, elevationDeg: 0, panXmm: 0, panYmm: 0, zoom: 1, ...base });
      send(realm, { kind: "status", id: 10 });
      expect(await waitReply(2, "rayFacts")).toMatchObject({ ok: true });
      send(realm, { kind: "capture", id: 3, revision: 2, view: 3, ...base });
      await requested;

      const appearance = { kind: "rayAppearance", residencyId: RESIDENCY,
        change: { kind: "opacity", preset: "ramp" }, ...base };
      send(realm, { ...appearance, id: 4 });
      const applied = await waitReply(4, "rayAppearanceFacts");
      expect(applied).toMatchObject({ ok: true, opacity: "ramp" });
      expect(applied).not.toHaveProperty("presented");
      finishLoading();
      expect(await waitReply(3, "capture")).toMatchObject({ ok: false, name: "capture-superseded" });
      expect(source).not.toHaveBeenCalled();
      expect(encodeRenderedCanvas).not.toHaveBeenCalled();

      const expectCurrentCapture = async (id: number, revision: number) => {
        send(realm, { kind: "capture", id, revision, view: 3, ...base });
        expect(await waitReply(id, "capture")).toMatchObject({
          ok: true, publication: 2, revision, residencyId: RESIDENCY, viewport: 2, width: 8, height: 4, blob,
        });
      };
      await expectCurrentCapture(5, 4);
      presented = false;
      send(realm, { ...appearance, id: 6 });
      expect(await waitReply(6, "rayAppearanceFacts")).toMatchObject({ ok: true });
      await expectCurrentCapture(7, 6);

      apply.mockImplementationOnce((_input, reply) => {
        reply.setUint32(0, 73, true);
        return true;
      });
      send(realm, { ...appearance, id: 8 });
      expect(await waitReply(8, "status")).toMatchObject({ ok: false, name: "ray-not-presented" });
      await expectCurrentCapture(9, 8);
      expect(source.mock.calls).toEqual(Array.from({ length: 3 }, () => [RESIDENCY, 2, 3]));

      apply.mockImplementationOnce((_input, reply) => {
        reply.setUint32(0, 32, true);
        return true;
      });
      send(realm, { ...appearance, id: 11 });
      expect(await waitReply(11, "status")).toMatchObject({ ok: false, name: "device-lost" });
      expect(recover).toHaveBeenCalledOnce();
    } finally {
      finishLoading();
      vi.doUnmock(encoderUrl);
    }
  });

  it("forwards no plane fields for a presented event that names no plane, D2", async () => {
    const fixture = makeGlue();
    // The no-plane mode `push_presented` writes when the worker cannot
    // name the plane it presented, the window tick's present before any
    // plane drew. No plane request carries it, the modes are 0 to 4. The
    // thickness still forwards, the payload's zero writing 0.0, a draw
    // that names no slab.
    const payload = new Uint8Array(32);
    const view = new DataView(payload.buffer);
    view.setBigUint64(0, BigInt(RESIDENCY), true);
    view.setUint32(8, 0xffffffff, true);
    fixture.nextRing(ringBytes([{ kind: 6, viewport: 2, payload }]));
    const realm = await bindCell(fixture);
    send(realm, { kind: "status", id: 32 });
    const events = await until(
      () => latestEntry((message) => message.kind === "events")?.message,
      "the forwarded ring events",
    );
    const list = events.events as Array<Record<string, unknown>>;
    expect(list).toHaveLength(1);
    expect(list[0]).toMatchObject({ kind: "presented", viewport: 2, residency: RESIDENCY, slabThickness: 0 });
    expect(list[0]).not.toHaveProperty("mode");
    expect(list[0]).not.toHaveProperty("index");
    expect(list[0]).not.toHaveProperty("horizontal");
    expect(list[0]).not.toHaveProperty("vertical");
  });

  it("answers a plane with the flattened facts and the residency id", async () => {
    const fixture = makeGlue();
    fixture.nextRing(ringBytes([
      { kind: 6, viewport: 2, payload: refusedPayload(RESIDENCY, 0) },
    ]));
    const realm = await bindCell(fixture);
    send(realm, {
      kind: "plane", id: 11, generation: 1, series: SERIES, viewport: 2,
      mode: 1, index: 0, horizontal: 0, vertical: 0,
    });
    const reply = await waitReply(11, "facts");
    expect(reply).toMatchObject({
      ok: true, residencyId: RESIDENCY, viewport: 2, generation: 1,
      width: 4, height: 3, columnMm: 1.5, rowMm: 0.75, absent: 0,
      letters: ["L", "R", "H", "F"],
      windowCentre: -823, windowWidth: 400, windowFunction: 0,
      maxThicknessMm: 6.4,
    });
    expect(fixture.calls).toContain(`volume_plane:${RESIDENCY}:2:1:0:0:0`);
    expect(fixture.calls).toContain("volume_facts:2");
    // S3: no message drains the ring as a side effect. The drain is the
    // frame's `status` message and nothing else.
    expect(fixture.calls).not.toContain("volume_drain_events");
    send(realm, { kind: "status", id: 40 });
    await until(
      () => latestEntry((message) => message.kind === "events")?.message,
      "the frame's drained events",
    );
    expect(fixture.calls.filter((call) => call === "volume_drain_events")).toHaveLength(1);
  });

  it("keeps acquired display order separate from held spatial facts", async () => {
    const acquiredFacts = new Uint8Array(40);
    const view = new DataView(acquiredFacts.buffer);
    const store = (index: number, originZ: number) => {
      [index, 10, 20, originZ, originZ].forEach((value, slot) => view.setFloat64(slot * 8, value, true));
    };
    const read = vi.fn(() => acquiredFacts);
    const fixture = makeGlue({ volume_acquired_facts: read });
    const realm = await bindCell(fixture);
    const request = { kind: "plane", generation: 1, series: SERIES, viewport: 2, horizontal: 0, vertical: 0 };

    store(2, 20);
    send(realm, { ...request, id: 81, mode: 0, index: 0 });
    expect(await waitReply(81, "facts")).not.toHaveProperty("acquired");
    expect(read).not.toHaveBeenCalled();
    expect(fixture.calls).toContain(`volume_plane:${RESIDENCY}:2:0:0:0:0`);
    send(realm, { kind: "acquired-facts", id: 82, generation: 1, series: SERIES, viewport: 2 });
    expect(await waitReply(82, "acquiredFacts")).toMatchObject({
      ok: true, residencyId: RESIDENCY, generation: 1,
      acquired: { spatialIndex: 2, origin: [10, 20, 20], slicePositionMm: 20 },
    });

    store(0.5, 5);
    send(realm, { ...request, id: 83, mode: 5, index: 0.5 });
    expect(await waitReply(83, "facts")).toMatchObject({
      ok: true, residencyId: RESIDENCY, generation: 1,
      acquired: { spatialIndex: 0.5, origin: [10, 20, 5], slicePositionMm: 5 },
    });
    expect(fixture.calls).toContain(`volume_plane:${RESIDENCY}:2:5:0.5:0:0`);
    expect(read).toHaveBeenNthCalledWith(2, RESIDENCY, 2);

    send(realm, { ...request, id: 84, mode: 5, index: 0.75 });
    expect(await waitReply(84, "status")).toMatchObject({
      ok: false, code: 75, name: "plane-not-presented", residencyId: RESIDENCY, generation: 1,
    });
  });

  it("answers a refused plane by the code the failed call recorded", async () => {
    const fixture = makeGlue({
      volume_plane: () => 0,
    });
    fixture.setRefusal(37);
    const realm = await bindCell(fixture);
    send(realm, {
      kind: "plane", id: 12, generation: 1, series: SERIES, viewport: 2,
      mode: 1, index: 0, horizontal: 0, vertical: 0,
    });
    const refused = await waitReply(12, "status");
    expect(refused).toMatchObject({ ok: false, code: 37, name: "plane-incomplete", residencyId: RESIDENCY, viewport: 2 });
    expect(fixture.calls).not.toContain("volume_facts:2");
  });

  it("answers a slab with the flattened slab facts and the residency id", async () => {
    const fixture = makeGlue();
    const realm = await bindCell(fixture);
    send(realm, {
      kind: "slab", id: 21, generation: 1, series: SERIES, viewport: 2,
      mode: 1, index: 2, horizontal: 0, vertical: 0, thicknessMm: 4.8, blend: 2,
    });
    const reply = await waitReply(21, "slabFacts");
    expect(reply).toMatchObject({
      ok: true, residencyId: RESIDENCY, viewport: 2, generation: 1,
      width: 4, height: 3, columnMm: 1.5, rowMm: 0.75, absent: 0,
      letters: ["L", "R", "H", "F"],
      windowCentre: -823, windowWidth: 400, windowFunction: 0,
      maxThicknessMm: 3.2, sampleCount: 5, blend: 2, stepMm: 1.6,
      thicknessMm: 4.8, index: 2,
    });
    expect(fixture.calls).toContain(
      `volume_slab:${RESIDENCY}:2:1:2:0:0:4.8:2`,
    );
    expect(fixture.calls).toContain("volume_slab_facts:2");
  });

  it("batches two applied ray cameras on the frame boundary", async () => {
    // F-124 extends the fixed ray record to 188 bytes. Bytes 92 to 108 are the level
    // readout and bytes 108 to 180 the budget, charge and residency trace.
    const record = new Uint8Array(376);
    const view = new DataView(record.buffer);
    for (const [offset, azimuth] of [[0, 330], [188, 45]] as const) {
      view.setBigUint64(offset + 4, BigInt(RESIDENCY), true);
      [azimuth, 18, 1.5, -3, 2].forEach((value, index) => view.setFloat64(offset + 12 + index * 8, value, true));
      [600, 400, 1, 4].forEach((value, index) => view.setUint32(offset + 52 + index * 4, value, true));
      view.setFloat64(offset + 68, 0.5, true);
      view.setBigUint64(offset + 76, 5n, true);
      view.setBigUint64(offset + 84, 9n, true);
      view.setBigUint64(offset + 108, 268435456n, true);
      view.setBigUint64(offset + 116, 123456n, true);
      view.setBigUint64(offset + 124, 234567n, true);
      view.setBigUint64(offset + 132, 7n, true);
      view.setBigUint64(offset + 140, 3n, true);
      view.setBigUint64(offset + 148, 11n, true);
      view.setBigUint64(offset + 156, 5n, true);
      view.setBigUint64(offset + 164, 6n, true);
      view.setBigUint64(offset + 172, 4n, true);
      view.setUint32(offset + 184, 1, true);
    }
    [0, 2, 3, 4].forEach((value, index) => view.setUint32(92 + index * 4, value, true));
    [3, 0, 0, 0].forEach((value, index) => view.setUint32(188 + 92 + index * 4, value, true));
    const calls: number[][] = [];
    const views: { input: DataView; output: DataView }[] = [];
    const fixture = makeGlue({ volume_draw_rays: (input: DataView, output: DataView, count: number) => {
      views.push({ input, output });
      for (let row = 0; row < count; row += 1) {
        const at = row * 64;
        calls.push([
          input.getUint32(at, true), input.getUint32(at + 4, true),
          ...Array.from({ length: 5 }, (_, index) => input.getFloat64(at + 8 + index * 8, true)),
          input.getFloat64(at + 48, true), input.getUint32(at + 56, true),
        ]);
      }
      new Uint8Array(output.buffer).set(record.subarray(0, count * 188));
      if (views.length === 2) output.setFloat64(12, input.getFloat64(8, true), true);
      return true;
    } });
    const realm = await bindCell(fixture);
    send(realm, stageMessage({ id: 12, viewport: 3 }));
    await waitReply(12, "status");
    const request = {
      kind: "ray", id: 21, generation: 1, series: SERIES, viewport: 2,
      azimuthDeg: -30, elevationDeg: 18, panXmm: 1.5, panYmm: -3, zoom: 2,
      depth: 0.25,
    };
    send(realm, request);
    send(realm, { ...request, id: 22, viewport: 3, azimuthDeg: 45 });
    send(realm, { kind: "status", id: 23 });
    const first = await waitReply(21, "rayFacts");
    expect(first).toMatchObject({
      ok: true, generation: 1, residencyId: RESIDENCY, viewport: 2,
      azimuthDeg: 330, elevationDeg: 18, panXmm: 1.5, panYmm: -3, zoom: 2,
      width: 600, height: 400, residentBricks: 1, totalBricks: 4,
      millimetresPerPixel: 0.5, brickUploads: 5, submissions: 9,
      budgetBytes: 268435456, usedBytes: 123456, peakBytes: 234567, hits: 7, misses: 3,
      speculativeAdmissions: 11, speculativeReleases: 5,
      prefetchCandidates: 6, speculativePromotions: 4,
      lod: { state: "available", level: 2, visibleBricks: 3, totalBricks: 4 },
    });
    expect(await waitReply(22, "rayFacts")).toMatchObject({
      ok: true, viewport: 3, azimuthDeg: 45, submissions: 9,
      lod: { state: "pyramid-budget", level: 0, visibleBricks: 0, totalBricks: 0 },
    });
    send(realm, { ...request, id: 25, azimuthDeg: 63, depth: 0.75 });
    send(realm, { kind: "status", id: 26 });
    expect(await waitReply(25, "rayFacts")).toMatchObject({ ok: true, azimuthDeg: 63 });
    // F-122. The focused lookahead control is an accepted own key on a ray
    // request and packs zero at offset 56, where an ordinary request packs 1.
    send(realm, { ...request, id: 27, prefetch: false });
    send(realm, { kind: "status", id: 28 });
    expect(await waitReply(27, "rayFacts")).toMatchObject({ ok: true, azimuthDeg: 330 });
    expect(first).toMatchObject({ azimuthDeg: 330 });
    expect(views[1]?.input).toBe(views[0]?.input);
    expect(views[1]?.output).toBe(views[0]?.output);
    send(realm, { ...request, id: 24, generation: 0 });
    expect(await waitReply(24, "status")).toMatchObject({ ok: false, generation: 1 });
    expect(calls).toEqual([
      [RESIDENCY, 2, -30, 18, 1.5, -3, 2, 0.25, 1], [RESIDENCY, 3, 45, 18, 1.5, -3, 2, 0.25, 1],
      [RESIDENCY, 2, 63, 18, 1.5, -3, 2, 0.75, 1],
      [RESIDENCY, 2, -30, 18, 1.5, -3, 2, 0.25, 0],
    ]);
  });

  it("returns the ray's named refusal ahead of any drained ring event", async () => {
    const fixture = makeGlue({ volume_draw_rays: (_input: DataView, output: DataView) => {
      fixture.calls.push("volume_draw_rays");
      output.setUint32(0, 71, true);
      // F-120: a refused ray still names the level its view selected.
      [0, 3, 2, 2].forEach((value, index) => output.setUint32(92 + index * 4, value, true));
      return true;
    } });
    const realm = await bindCell(fixture);
    send(realm, {
      kind: "ray", id: 21, generation: 1, series: SERIES, viewport: 2,
      azimuthDeg: 0, elevationDeg: 0, panXmm: 0, panYmm: 0, zoom: 1,
    });
    send(realm, { kind: "status", id: 22 });
    expect(await waitReply(21, "status")).toMatchObject({
      ok: false, code: 71, name: "ray-capacity", residencyId: RESIDENCY, generation: 1,
      lod: { state: "available", level: 3, visibleBricks: 2, totalBricks: 2 },
    });
    expect(fixture.calls.slice(-2)).toEqual(["volume_draw_rays", "volume_drain_events"]);
  });

  it("packs the six-plane appearance boundary and publishes only matched surface facts", async () => {
    const planes = Array.from({ length: 6 }, (_, index) => ({
      originMm: [10, 20 + index / 2, 30], normal: [0, index % 2 ? -1 : 1, 0],
    }));
    const apply = vi.fn((input: DataView, output: DataView) => {
      expect(input.byteLength).toBe(304);
      expect(output.byteLength).toBe(360);
      expect([0, 4, 8, 12].map((at) => input.getUint32(at, true))).toEqual([2, RESIDENCY, 3, 6]);
      output.setUint32(4, RESIDENCY, true);
      output.setUint32(8, 1, true);
      output.setUint32(12, 1, true);
      output.setFloat32(16, 0.25, true);
      output.setFloat32(20, 0.75, true);
      output.setUint32(24, 6, true);
      output.setFloat64(32, 10.5, true);
      output.setFloat64(40, 20.5, true);
      output.setFloat64(48, 30.5, true);
      output.setBigUint64(56, 5n, true);
      output.setBigUint64(64, 0x1_0000_0007n, true);
      for (const [index, plane] of planes.entries()) {
        for (const [lane, value] of [...plane.originMm, ...plane.normal].entries()) {
          expect(input.getFloat64(16 + index * 48 + lane * 8, true)).toBe(value);
          output.setFloat64(72 + index * 48 + lane * 8, value, true);
        }
      }
      return true;
    });
    const draw = vi.fn(() => true);
    const realm = await bindCell(makeGlue({ volume_ray_appearance: apply, volume_draw_rays: draw }));
    const request = { kind: "rayAppearance", id: 51, viewport: 2, generation: 1, series: SERIES,
      residencyId: RESIDENCY, change: { kind: "clip", planes } };
    send(realm, request);
    expect(await waitReply(51, "rayAppearanceFacts")).toEqual({ kind: "rayAppearanceFacts", id: 51,
      ok: true, viewport: 2, generation: 1, residencyId: RESIDENCY, opacity: "ramp", colour: "stops",
      ambient: 0.25, diffuse: 0.75, planes, centre: [10.5, 20.5, 30.5], brickUploads: 5, submissions: 0x1_0000_0007 });
    expect(apply).toHaveBeenCalledTimes(1);
    expect(draw).not.toHaveBeenCalled();
    apply.mockImplementationOnce(() => true);
    send(realm, { ...request, id: 52 });
    expect(await waitReply(52, "status")).toMatchObject({ ok: false, name: "wrong-residency" });
  });

  it("prices an addressed ray without flushing queued draws or inventing a price on refusal", async () => {
    // F-123's fixed cost record prices three U16 cells and twelve indirection
    // entries: 3 * 64^3 * 2 bytes plus 12 * 4 bytes.
    const estimate = vi.fn((input: DataView, output: DataView) => {
      expect(input.byteLength).toBe(64);
      expect(output.byteLength).toBe(80);
      expect(input.getUint32(0, true)).toBe(2);
      expect(input.getUint32(4, true)).toBe(RESIDENCY);
      expect(input.getUint32(12, true)).toBe(1);
      expect(input.getFloat64(48, true)).toBe(2.5);
      expect(input.getFloat64(56, true)).toBe(0.25);
      output.setUint32(8, 1, true);
      output.setUint32(12, 3, true);
      output.setUint32(16, 12, true);
      output.setBigUint64(24, 1_572_864n, true);
      output.setBigUint64(32, 48n, true);
      output.setBigUint64(40, 1_572_912n, true);
      output.setBigUint64(48, 268_435_456n, true);
      output.setBigUint64(56, 4_194_304n, true);
      output.setUint32(64, input.getUint32(8, true), true);
      return true;
    });
    const draw = vi.fn(() => true);
    const realm = await bindCell(makeGlue({ volume_ray_cost: estimate, volume_draw_rays: draw }));
    const camera = { viewport: 2, generation: 1, series: SERIES,
      azimuthDeg: 0, elevationDeg: 0, panXmm: 0, panYmm: 0, zoom: 2.5, depth: 0.25 };
    const request = { ...camera, kind: "ray-cost", sequence: 41, residencyId: RESIDENCY };
    send(realm, { ...request, id: 71, generation: 0 });
    expect(await waitReply(71, "status")).toMatchObject({ ok: false, name: "InvalidValue" });
    send(realm, { ...request, id: 70, residencyId: RESIDENCY + 1 });
    expect(await waitReply(70, "status")).toMatchObject({ ok: false, name: "wrong-residency" });
    expect(estimate).not.toHaveBeenCalled();

    send(realm, { ...request, id: 72 });
    expect(await waitReply(72, "rayCost")).toEqual({
      kind: "rayCost", id: 72, ok: true, viewport: 2, generation: 1, residencyId: RESIDENCY,
      sequence: 41, level: 1, visible: 3, total: 12, cellBytes: 1_572_864n,
      indirectionBytes: 48n, estimatedBytes: 1_572_912n, budgetBytes: 268_435_456n, usedBytes: 4_194_304n,
    });
    for (const [state, name] of [[3, "pyramid-budget"], [5, "pyramid-pending"], [6, "incomplete-volume"]] as const) {
      estimate.mockImplementationOnce((input, output) => {
        output.setUint32(4, state, true);
        output.setUint32(64, input.getUint32(8, true), true);
        return true;
      });
      const id = 73 + state;
      send(realm, { ...request, id, sequence: id });
      const refusal = await waitReply(id, "status");
      expect(refusal).toMatchObject({ ok: false, name });
      expect(refusal).not.toHaveProperty("estimatedBytes");
    }
    estimate.mockImplementationOnce(() => true);
    send(realm, { ...request, id: 80, sequence: 80 });
    expect(await waitReply(80, "status")).toMatchObject({ ok: false, name: "no-view" });

    send(realm, { ...camera, kind: "ray", id: 74 });
    send(realm, { ...request, id: 75, sequence: 43 });
    expect(await waitReply(75, "status")).toMatchObject({ ok: false, name: "ray-not-presented" });
    expect(estimate).toHaveBeenCalledTimes(5);
    expect(draw).not.toHaveBeenCalled();
  });

  it("rejects stale and malformed appearance commands before native writes and names native refusal", async () => {
    const apply = vi.fn((_input: DataView, output: DataView) => {
      output.setUint32(0, 86, true);
      return true;
    });
    const realm = await bindCell(makeGlue({ volume_ray_appearance: apply }));
    const request = { kind: "rayAppearance", viewport: 2, generation: 1, series: SERIES, residencyId: RESIDENCY };
    const invalid = [
      [{ ...request, id: 53, change: { kind: "reset", extra: true } }, "UnknownOption"],
      [{ ...request, id: 54, generation: 0, change: { kind: "reset" } }, "InvalidValue"],
      [{ ...request, id: 55, residencyId: RESIDENCY + 1, change: { kind: "reset" } }, "wrong-residency"],
      [{ ...request, id: 56, change: { kind: "clip", planes: Array(7).fill({}) } }, "ray-clip-count"],
      [{ ...request, id: 57, change: { kind: "shade", ambient: Infinity, diffuse: 0.5 } }, "ray-appearance"],
      [{ ...request, id: 58, change: { kind: "clip", planes: [{ originMm: [NaN, 0, 0], normal: [1, 0, 0] }] } }, "ray-clip-not-finite"],
    ] as const;
    for (const [message, name] of invalid) {
      send(realm, message);
      expect(await waitReply(message.id, "status")).toMatchObject({ ok: false, name });
    }
    expect(apply).not.toHaveBeenCalled();
    send(realm, { ...request, id: 59, change: { kind: "clip", planes: [{ originMm: [1, 2, 3], normal: [0, 0, 0] }] } });
    expect(await waitReply(59, "status")).toMatchObject({ ok: false, code: 86, name: "ray-clip-zero-normal" });
    expect(apply).toHaveBeenCalledTimes(1);
  });

  it.each([true, false])("replays the same admitted ray controls after recovery, ready %s", async (ready) => {
    const lost = new Uint8Array(92);
    new DataView(lost.buffer).setUint32(0, 32, true);
    const drawn = new Uint8Array(92);
    const data = new DataView(drawn.buffer);
    data.setBigUint64(4, BigInt(RESIDENCY), true);
    data.setFloat64(12, 45, true);
    data.setFloat64(44, 2, true);
    const frames: number[][] = [];
    const views: { input: DataView; output: DataView }[] = [];
    let recoveries = 0;
    const fixture = makeGlue({
      volume_draw_rays: (input: DataView, output: DataView, count: number) => {
        expect(count).toBe(1);
        views.push({ input, output });
        frames.push([
          input.getUint32(0, true), input.getUint32(4, true),
          ...Array.from({ length: 5 }, (_, index) => input.getFloat64(8 + index * 8, true)),
        ]);
        new Uint8Array(output.buffer).set(recoveries && ready ? drawn : lost);
        return recoveries === 0 || ready;
      },
      volumeRecover: async () => { recoveries += 1; return 1; },
    });
    const realm = await bindCell(fixture);
    send(realm, {
      kind: "ray", id: 21, generation: 1, series: SERIES, viewport: 2,
      azimuthDeg: 45, elevationDeg: 0, panXmm: 0, panYmm: 0, zoom: 2,
    });
    send(realm, { kind: "status", id: 22 });
    if (ready) {
      expect(await waitReply(21, "rayFacts")).toMatchObject({ ok: true, azimuthDeg: 45, zoom: 2 });
    } else {
      expect(await waitReply(21, "status")).toMatchObject({ ok: false, code: 32 });
    }
    expect(recoveries).toBe(1);
    expect(views[1]?.input).toBe(views[0]?.input);
    expect(views[1]?.output).not.toBe(views[0]?.output);
    const expected = [RESIDENCY, 2, 45, 0, 0, 0, 2];
    expect(frames).toEqual([expected, expected]);
  });

  it("refuses a slab by the code the failed call recorded, carrying the requested frame's maximum", async () => {
    const fixture = makeGlue({
      volume_slab: () => 0,
      // The cell's drawn record, which the reply keeps only when the
      // refusal field carries none, D1 and S1's lead ruling after slice
      // 3b review pass 6.
      volume_facts: () => factsRecord(2, 3.2),
      // No held slab on this cell, so the drawn record is empty and the
      // refusal carries the requested frame's maximum from the refusal
      // record alone, AC21's shape. The stub logs the call, so the row
      // asserts the worker's own read of the held record, which the
      // worker does ask for on this path.
      volume_slab_facts: (viewport: number) => {
        fixture.calls.push(`volume_slab_facts:${viewport}`);
        return new Uint8Array(0);
      },
    });
    fixture.setRefusal(66);
    // The refusal record's own maximum rides the reply in its own field,
    // ruling D2 and D1 and S1's lead ruling after slice 3b review pass 6,
    // never read out of the cell.
    fixture.setRefusalMax(3.2);
    const realm = await bindCell(fixture);
    send(realm, {
      kind: "slab", id: 22, generation: 1, series: SERIES, viewport: 2,
      mode: 2, index: 2, horizontal: 0, vertical: 0, thicknessMm: 6.4, blend: 0,
    });
    const refused = await waitReply(22, "status");
    expect(refused).toMatchObject({
      ok: false, code: 66, name: "slab-incomplete",
      residencyId: RESIDENCY, viewport: 2, generation: 1,
      maxThicknessMm: 3.2,
    });
    expect(fixture.calls).toContain("volume_slab_facts:2");
  });

  it("refuses a thickness-0 slab message by name, AC14's worker row", async () => {
    // D1's ruling: a slab message at thickness 0, or negative zero,
    // refuses slab-thickness and never draws the plane. Q1's
    // thickness-0 rule is the page's own, which sends plane at 0 and
    // never slab. The stub answers the refusal the worker recorded.
    const fixture = makeGlue({
      volume_slab: (
        handle: number, viewport: number, mode: number,
        index: number, horizontal: number, vertical: number,
        thicknessMm: number, blend: number,
      ) => {
        fixture.calls.push(
          `volume_slab:${handle}:${viewport}:${mode}:${index}:${horizontal}:${vertical}:${thicknessMm}:${blend}`,
        );
        return 0;
      },
      volume_facts: () => factsRecord(2, 0),
      volume_slab_facts: () => new Uint8Array(0),
    });
    fixture.setRefusal(60);
    const realm = await bindCell(fixture);
    send(realm, {
      kind: "slab", id: 26, generation: 1, series: SERIES, viewport: 2,
      mode: 1, index: 0, horizontal: 0, vertical: 0, thicknessMm: 0, blend: 0,
    });
    const refused = await waitReply(26, "status");
    expect(refused).toMatchObject({
      ok: false, code: 60, name: "slab-thickness",
      residencyId: RESIDENCY, viewport: 2, generation: 1,
    });
    send(realm, {
      kind: "slab", id: 27, generation: 1, series: SERIES, viewport: 2,
      mode: 1, index: 0, horizontal: 0, vertical: 0, thicknessMm: -0, blend: 0,
    });
    const negativeZero = await waitReply(27, "status");
    expect(negativeZero).toMatchObject({
      ok: false, code: 60, name: "slab-thickness",
    });
    // Both sends reached the export: the worker never routes a 0 or -0
    // thickness to the plane path. The template spells -0 as 0, the
    // number the export receives, so the first send alone satisfies a
    // `toContain` and the row counts both calls.
    expect(
      fixture.calls.filter(
        (call) => call === `volume_slab:${RESIDENCY}:2:1:0:0:0:0:0`,
      ).length,
    ).toBe(2);
  });

  it("answers a drawn thickness-0 slab like any slab, no JS special case", async () => {
    // D1's ruling, the worker's own half: the reply kind follows the
    // export's outcome, never the thickness. The Rust admission refuses
    // 0 by name, and when the export answers drawn the worker replies
    // the slab facts, so a JavaScript thickness-0 branch has nothing to
    // answer. The stub draws, which the real export never does at 0, to
    // pin the absence of the special case.
    const fixture = makeGlue({
      volume_slab: (
        handle: number, viewport: number, mode: number,
        index: number, horizontal: number, vertical: number,
        thicknessMm: number, blend: number,
      ) => {
        fixture.calls.push(
          `volume_slab:${handle}:${viewport}:${mode}:${index}:${horizontal}:${vertical}:${thicknessMm}:${blend}`,
        );
        return 1;
      },
    });
    const realm = await bindCell(fixture);
    send(realm, {
      kind: "slab", id: 29, generation: 1, series: SERIES, viewport: 2,
      mode: 1, index: 0, horizontal: 0, vertical: 0, thicknessMm: 0, blend: 0,
    });
    const reply = await waitReply(29, "slabFacts");
    expect(reply).toMatchObject({
      ok: true, residencyId: RESIDENCY, viewport: 2, generation: 1,
    });
  });

  it("keeps the requested maximum beside the drawn record on a refusal, ruling S5", async () => {
    const fixture = makeGlue({
      volume_slab: () => 0,
      // The cell's drawn record, whose own maximum the reply must never
      // offer for the requested frame.
      volume_facts: () => factsRecord(2, 6.4),
      // A held slab whose own record names a different maximum, 3.2.
      volume_slab_facts: () => slabFactsRecord(2),
    });
    fixture.setRefusal(63);
    // The refusal record's own maximum, which the reply carries in its
    // own field, ruling D2 and D1 and S1's lead ruling after slice 3b
    // review pass 6, never written into the cell.
    fixture.setRefusalMax(6.4);
    const realm = await bindCell(fixture);
    send(realm, {
      kind: "slab", id: 28, generation: 1, series: SERIES, viewport: 2,
      mode: 2, index: 2, horizontal: 0, vertical: 0, thicknessMm: 6.4, blend: 0,
    });
    const refused = await waitReply(28, "status");
    expect(refused).toMatchObject({
      ok: false, code: 63, name: "slab-budget",
      residencyId: RESIDENCY, viewport: 2, generation: 1,
      maxThicknessMm: 6.4,
    });
    expect(refused.drawn).toMatchObject({
      width: 4, height: 3, maxThicknessMm: 3.2,
      sampleCount: 5, blend: 2, stepMm: 1.6, thicknessMm: 4.8, index: 2,
    });
  });

  it("leaves the maximum absent when the refusal carries none, N1", async () => {
    // N1's lead ruling after slice 3b review pass 7: a refusal whose frame
    // did not resolve carries no maximum, and the reply's top-level
    // `maxThicknessMm` is absent, never the held frame's value, which the
    // drawn record under `drawn` already carries.
    const fixture = makeGlue({
      volume_slab: () => 0,
      volume_slab_facts: () => new Uint8Array(0),
    });
    fixture.setRefusal(60);
    fixture.setRefusalMax(undefined);
    const realm = await bindCell(fixture);
    send(realm, {
      kind: "slab", id: 30, generation: 1, series: SERIES, viewport: 2,
      mode: 2, index: 9, horizontal: 0, vertical: 0, thicknessMm: 4.8, blend: 0,
    });
    const refused = await waitReply(30, "status");
    expect(refused).toMatchObject({
      ok: false, code: 60, name: "slab-thickness",
      residencyId: RESIDENCY, viewport: 2, generation: 1,
    });
    expect("maxThicknessMm" in refused).toBe(false);
  });

  it("refuses a slab message's unknown own key the F-230 way", async () => {
    const fixture = makeGlue();
    const realm = await bindCell(fixture);
    send(realm, {
      kind: "slab", id: 23, generation: 1, series: SERIES, viewport: 2,
      mode: 1, index: 0, horizontal: 0, vertical: 0, thicknessMm: 4.8,
      blend: 0, extra: 1,
    });
    const extra = await waitReply(23, "status");
    expect(extra.ok).toBe(false);
    expect(extra.code).toBe("UnknownOption");
    send(realm, {
      kind: "slab", id: 24, generation: 1, series: SERIES, viewport: 2,
      mode: 1, index: 0, horizontal: 0, vertical: 0,
    });
    const missing = await waitReply(24, "status");
    expect(missing.ok).toBe(false);
    expect(missing.code).toBe("InvalidValue");
    expect(
      fixture.calls.filter((call) => call.startsWith("volume_slab")),
    ).toHaveLength(0);
  });

  it("refuses a facts record at the old 56-byte length, AC29's parse at its pinned offset", async () => {
    const fixture = makeGlue({
      volume_facts: () => new Uint8Array(56),
    });
    const realm = await bindCell(fixture);
    send(realm, {
      kind: "plane", id: 25, generation: 1, series: SERIES, viewport: 2,
      mode: 1, index: 0, horizontal: 0, vertical: 0,
    });
    const refused = await waitReply(25, "status");
    expect(refused.ok).toBe(false);
    expect(refused.code).toBe("ExportUnavailable");
  });

  it("checks the generation on every cell message and echoes the current one", async () => {
    const fixture = makeGlue();
    const realm = await bindCell(fixture);
    send(realm, {
      kind: "plane", id: 13, generation: 99, series: SERIES, viewport: 2,
      mode: 1, index: 0, horizontal: 0, vertical: 0,
    });
    const stale = await waitReply(13, "status");
    expect(stale.ok).toBe(false);
    expect(stale.code).toBe("InvalidValue");
    expect(fixture.calls.filter((call) => call.startsWith("volume_plane"))).toHaveLength(0);
    send(realm, stageMessage({ id: 14, viewport: 2, generation: 2, canvas: undefined }));
    const replaced = await waitReply(14, "status");
    expect(replaced).toMatchObject({ ok: true, generation: 2 });
    send(realm, {
      kind: "plane", id: 15, generation: 1, series: SERIES, viewport: 2,
      mode: 1, index: 0, horizontal: 0, vertical: 0,
    });
    const staleAfter = await waitReply(15, "status");
    expect(staleAfter.code).toBe("InvalidValue");
    expect(staleAfter.generation).toBe(2);
  });

  it("refuses a stale generation on construct, window, probe and bytes, each before its call", async () => {
    // S5's W4, W5, W6 rows: the generation check on every kind is its own
    // test, so removing one check goes red here and not only on plane.
    const fixture = makeGlue();
    const realm = await bindCell(fixture);
    send(realm, { kind: "construct", id: 50, generation: 99, series: SERIES, viewport: 2 });
    const construct = await waitReply(50, "status");
    expect(construct.ok).toBe(false);
    expect(construct.code).toBe("InvalidValue");
    expect(fixture.calls.filter((call) => call.startsWith("volume_construct"))).toHaveLength(0);
    send(realm, {
      kind: "window", id: 51, generation: 99, series: SERIES, viewport: 2,
      centre: 40, width: 400, invert: 0, function: 0,
    });
    const window = await waitReply(51, "status");
    expect(window.ok).toBe(false);
    expect(window.code).toBe("InvalidValue");
    expect(fixture.calls.filter((call) => call.startsWith("volume_window"))).toHaveLength(0);
    send(realm, {
      kind: "probe", id: 52, generation: 99, series: SERIES, viewport: 2, column: 1, row: 1,
    });
    const probe = await waitReply(52, "status");
    expect(probe.ok).toBe(false);
    expect(probe.code).toBe("InvalidValue");
    expect(fixture.calls.filter((call) => call.startsWith("volume_probe"))).toHaveLength(0);
    const buffer = new Uint8Array([1]).buffer;
    send(realm, {
      kind: "bytes", id: 53, generation: 99, series: SERIES, viewport: 2,
      index: 0, responseKind: 0, buffer,
    });
    const bytes = await waitReply(53, "status");
    expect(bytes.ok).toBe(false);
    expect(bytes.code).toBe("InvalidValue");
    expect(fixture.calls.filter((call) => call.startsWith("volume_stage"))).toHaveLength(0);
  });

  it("refuses a window message's file window index by its own name", async () => {
    // S2: the file window index is refused by name, a plane has no file
    // window, and the generic unknown-option answer names no key. S4's
    // ruling: the refusal carries its own nonzero code in the vocabulary
    // table, never 0.
    const fixture = makeGlue();
    const realm = await bindCell(fixture);
    send(realm, {
      kind: "window", id: 54, generation: 1, series: SERIES, viewport: 2,
      centre: 40, width: 400, invert: 0, function: 0, fileWindowIndex: 2,
    });
    const refused = await waitReply(54, "status");
    expect(refused.ok).toBe(false);
    expect(refused.name).toBe("file-window-index");
    expect(refused.code).toBe(44);
    expect(fixture.calls.filter((call) => call.startsWith("volume_window"))).toHaveLength(0);
  });

  it("names a canvas bind's own refusal, never decode", async () => {
    // S2: the canvas exports reject with the refusal's own name string,
    // and the bind reply carries that name with its vocabulary code, so a
    // bind that cannot complete never answers the generic decode.
    const fixture = makeGlue({
      attachVolumeCanvas: async (viewport: number) => {
        if (viewport !== 2) throw "raster-refused";
        return 1;
      },
    });
    const realm = await bindCell(fixture);
    const canvas = new OffscreenCanvas(8, 8);
    send(realm, {
      kind: "stage", id: 60, viewport: 3, generation: 1,
      canvas, width: 8, height: 8, dpr: 1,
    });
    const refused = await waitReply(60, "status");
    expect(refused.ok).toBe(false);
    expect(refused.name).toBe("raster-refused");
    expect(refused.code).toBe(39);
    expect(refused.name).not.toBe("decode");
  });

  it("answers a bind rejection the vocabulary does not name with device-open", async () => {
    // D2, review pass 3: the canvas table's own rejection text, the
    // browser's consumed-adapter error among it, never reaches the page as
    // a name or as code 0. The bind answers the fixed device-open refusal
    // with its own nonzero code, and no input text crosses anywhere in
    // the reply.
    const raw = 'the adapter did not open a device: JsValue(OperationError: ' +
      'Failed to execute \'requestDevice\' on \'GPUAdapter\': adapter is "consumed"';
    const fixture = makeGlue({
      attachVolumeCanvas: async (viewport: number) => {
        if (viewport !== 2) throw raw;
        return 1;
      },
    });
    const realm = await bindCell(fixture);
    const canvas = new OffscreenCanvas(8, 8);
    send(realm, {
      kind: "stage", id: 61, viewport: 3, generation: 1,
      canvas, width: 8, height: 8, dpr: 1,
    });
    const refused = await waitReply(61, "status");
    expect(refused.ok).toBe(false);
    expect(refused.name).toBe("device-open");
    expect(refused.code).toBe(45);
    expect(JSON.stringify(refused)).not.toContain("requestDevice");
    expect(JSON.stringify(refused)).not.toContain("consumed");
  });

  it("recovers from a device loss before the next operation and keeps the resize refused", async () => {
    const order: string[] = [];
    let lost = true;
    const fixture = makeGlue({
      resizeVolumeCanvas: async () => {
        order.push("resize");
        if (lost) throw "device-lost";
        return 1;
      },
      volumeRecover: async () => {
        order.push("recover");
        lost = false;
        return 1;
      },
    });
    const realm = await bindCell(fixture);
    const fields = { kind: "resize", generation: 1, viewport: 2, width: 16, height: 8, dpr: 2 };
    send(realm, { ...fields, id: 62 });
    send(realm, { ...fields, id: 63 });
    expect(await waitReply(62, "status")).toMatchObject({ ok: false, code: 32, name: "device-lost" });
    expect(await waitReply(63, "status")).toMatchObject({ ok: true, gpu: 1 });
    expect(order).toEqual(["resize", "recover", "resize"]);
  });

  it.each([
    ["rebuilt", 1, "device-lost", 32],
    ["still unavailable", 0, "fractional-resize-unpresented", 99],
    ["rebuild refused", null, "fractional-resize-unpresented", 99],
  ])("correlates a late fractional resize loss after recovery %s", async (_case, result, name, code) => {
    const order: string[] = [];
    const fixture = makeGlue({
      resizeVolumeCanvas: async () => {
        order.push("resize");
        if (order.length === 1) throw "fractional-resize-device-lost";
        return 1;
      },
      volumeRecover: async () => {
        order.push("recover");
        if (result === null) throw new Error("the replacement device refused");
        return result;
      },
    });
    const realm = await bindCell(fixture);
    const fields = { kind: "resize", generation: 1, viewport: 2, width: 16, height: 8, dpr: 2 };
    send(realm, { ...fields, id: 62 });
    send(realm, { ...fields, id: 63 });
    expect(await waitReply(62, "status")).toMatchObject({ ok: false, name, code, viewport: 2, generation: 1 });
    expect(await waitReply(63, "status")).toMatchObject({ ok: true, gpu: 1 });
    expect(order).toEqual(["resize", "recover", "resize"]);
  });

  it("attaches current held facts only to a window that restores a refused fractional resize", async () => {
    const record = new Uint8Array(40);
    const view = new DataView(record.buffer);
    [0.5, 11, 13, 5, 5].forEach((value, index) => view.setFloat64(index * 8, value, true));
    const acquired = vi.fn().mockReturnValueOnce(new Uint8Array()).mockReturnValue(record);
    const fixture = makeGlue({
      volume_acquired_facts: acquired,
      resizeVolumeCanvas: async () => { throw "fractional-resize-unpresented"; },
    });
    const realm = await bindCell(fixture);
    const window = { kind: "window", generation: 1, series: SERIES, viewport: 2,
      centre: 101, width: 29, invert: 0, function: 0 };
    send(realm, { ...window, id: 51 });
    expect(await waitReply(51, "status")).not.toHaveProperty("acquired");
    expect(acquired).not.toHaveBeenCalled();
    send(realm, { kind: "resize", id: 52, generation: 1, viewport: 2, width: 16, height: 8, dpr: 2 });
    expect(await waitReply(52, "status")).toMatchObject({ ok: false, code: 99 });
    send(realm, { ...window, id: 53 });
    expect(await waitReply(53, "status")).not.toHaveProperty("acquired");
    send(realm, { ...window, id: 54 });
    expect(await waitReply(54, "status")).toMatchObject({
      ok: true, viewport: 2, generation: 1, residencyId: RESIDENCY,
      acquired: { spatialIndex: 0.5, origin: [11, 13, 5], slicePositionMm: 5 },
    });
    send(realm, { ...window, id: 55 });
    expect(await waitReply(55, "status")).not.toHaveProperty("acquired");
    expect(acquired).toHaveBeenCalledTimes(2);
    expect(acquired).toHaveBeenCalledWith(RESIDENCY, 2);
  });

  it("retires the fractional window proof when a replacement generation stages", async () => {
    const acquired = vi.fn(() => new Uint8Array());
    const fixture = makeGlue({
      volume_acquired_facts: acquired,
      resizeVolumeCanvas: async () => { throw "fractional-resize-unpresented"; },
    });
    const realm = await bindCell(fixture);
    send(realm, { kind: "resize", id: 52, generation: 1, viewport: 2, width: 16, height: 8, dpr: 2 });
    expect(await waitReply(52, "status")).toMatchObject({ ok: false, code: 99 });
    send(realm, stageMessage({ id: 53, viewport: 2, generation: 2, canvas: undefined }));
    expect(await waitReply(53, "status")).toMatchObject({ ok: true, generation: 2 });
    send(realm, { kind: "window", id: 54, generation: 2, series: SERIES, viewport: 2,
      centre: 101, width: 29, invert: 0, function: 0 });
    expect(await waitReply(54, "status")).toMatchObject({ ok: true, generation: 2 });
    expect(acquired).not.toHaveBeenCalled();
  });

  it("answers a resize rejection the vocabulary does not name with device-open", async () => {
    // D1, review pass 4: the resize is the next message on the same canvas
    // the bind drew through, so the canvas table's own rejection text, the
    // surface reconfigure's wgpu text among it, never reaches the page as
    // a name or as code 0. The resize answers the fixed device-open
    // refusal with its own nonzero code, and no input text crosses
    // anywhere in the reply.
    const raw = "viewport table is busy: wgpu surface reconfigure failed: " +
      "the surface is outdated";
    const fixture = makeGlue({
      resizeVolumeCanvas: async (viewport: number) => {
        if (viewport === 2) throw raw;
        return 1;
      },
    });
    const realm = await bindCell(fixture);
    send(realm, { kind: "resize", id: 62, generation: 1, viewport: 2, width: 16, height: 8, dpr: 2 });
    const refused = await waitReply(62, "status");
    expect(refused.ok).toBe(false);
    expect(refused.name).toBe("device-open");
    expect(refused.code).toBe(45);
    expect(JSON.stringify(refused)).not.toContain("wgpu");
    expect(JSON.stringify(refused)).not.toContain("outdated");
  });

  it("keeps a resize rejection the vocabulary names with its own code", async () => {
    // S1, review pass 5 and the pass 6 lead ruling: the resize's canvas-table
    // rejection answers each cause's own name and code, not the bind's
    // device-open, and a named rejection crosses to the reply unchanged, the
    // same pass-through the bind's named refusals take. Every name the
    // vocabulary gains stands in this row, so a name the worker drops or
    // spells differently is red here and not only in the vocabulary pin.
    const names = [
      ["viewport-out-of-range", 49],
      ["table-busy", 50],
      ["no-surface", 51],
      ["tier-c-no-device", 52],
      ["empty-extent", 53],
      ["no-render-attachment", 54],
      ["no-present-mode", 55],
      ["no-alpha-mode", 56],
      ["surface-format", 57],
      ["surface-create", 58],
      ["fractional-resize-unpresented", 99],
    ];
    for (const [index, [name, code]] of names.entries()) {
      const fixture = makeGlue({
        resizeVolumeCanvas: async (viewport: number) => {
          if (viewport === 2) throw name;
          return 1;
        },
      });
      const realm = await bindCell(fixture);
      send(realm, { kind: "resize", id: 63 + index, generation: 1, viewport: 2, width: 16, height: 8, dpr: 2 });
      const refused = await waitReply(63 + index, "status");
      expect(refused.ok).toBe(false);
      expect(refused.name).toBe(name);
      expect(refused.code).toBe(code);
      expect(refused.name).not.toBe("device-open");
    }
    // The oversize surface keeps its own pass 5 name and code beside them.
    const fixture = makeGlue({
      resizeVolumeCanvas: async (viewport: number) => {
        if (viewport === 2) throw "oversize-surface";
        return 1;
      },
    });
    const realm = await bindCell(fixture);
    send(realm, { kind: "resize", id: 99, generation: 1, viewport: 2, width: 16, height: 8, dpr: 2 });
    const refused = await waitReply(99, "status");
    expect(refused.ok).toBe(false);
    expect(refused.name).toBe("oversize-surface");
    expect(refused.code).toBe(46);
    expect(refused.name).not.toBe("device-open");
  });

  it("refuses a probe message's unknown own key the F-230 way", async () => {
    // S5's W1 row: the probe kind's allowlist is its own test, so adding
    // an own key to the probe allowlist goes red here and not only on
    // stage.
    const fixture = makeGlue();
    const realm = await bindCell(fixture);
    send(realm, {
      kind: "probe", id: 55, generation: 1, series: SERIES, viewport: 2,
      column: 1, row: 1, extra: 1,
    });
    const refused = await waitReply(55, "status");
    expect(refused.code).toBe("UnknownOption");
    expect(fixture.calls.filter((call) => call.startsWith("volume_probe"))).toHaveLength(0);
  });

  it("windows the cell without a re-reslice and echoes the residency id", async () => {
    const fixture = makeGlue();
    const realm = await bindCell(fixture);
    send(realm, {
      kind: "window", id: 16, generation: 1, series: SERIES, viewport: 2,
      centre: -823, width: 4, invert: 0, function: 0,
    });
    const reply = await waitReply(16, "status");
    expect(reply).toMatchObject({ ok: true, residencyId: RESIDENCY, viewport: 2, generation: 1 });
    expect(fixture.calls).toContain(`volume_window:${RESIDENCY}:2:-823:4:0:0`);
    expect(fixture.calls.filter((call) => call.startsWith("volume_plane"))).toHaveLength(0);
  });

  it("probes the value and patient point and drains no ring for a probe", async () => {
    const fixture = makeGlue();
    const realm = await bindCell(fixture);
    send(realm, {
      kind: "probe", id: 17, generation: 1, series: SERIES, viewport: 2, column: 2, row: 1,
    });
    const reply = await waitReply(17, "probe");
    expect(reply).toMatchObject({
      ok: true, residencyId: RESIDENCY, viewport: 2, value: -800,
      patientX: 10, patientY: 20, patientZ: 30,
    });
    expect(fixture.calls).toContain(`volume_probe:${RESIDENCY}:2:2:1`);
    expect(fixture.calls).not.toContain("volume_drain_events");
  });

  it("answers a refused probe in its own reply, naming the refusal", async () => {
    const fixture = makeGlue({
      volume_probe: () => probeRefusalRecord(),
    });
    const realm = await bindCell(fixture);
    send(realm, {
      kind: "probe", id: 18, generation: 1, series: SERIES, viewport: 2, column: 2, row: 1,
    });
    const reply = await waitReply(18, "probe");
    expect(reply.ok).toBe(false);
    expect(reply.refusal).toMatchObject({ code: 31, name: "wrong-residency" });
    expect(reply.residencyId).toBe(RESIDENCY);
  });

  it("refuses a cursor message's unknown keys on the message, source and targets the F-230 way", async () => {
    // AC11. Each nested object is checked against its own exact key
    // list, refused like every message, and a refused cursor calls no
    // export.
    const fixture = makeGlue();
    const realm = await bindCell(fixture);
    const source = { kind: "cell", viewport: 2, generation: 1, series: SERIES, column: 1, row: 3 };
    const targets = [{ viewport: 2, generation: 1, series: SERIES }];
    send(realm, { kind: "cursor", id: 60, source, targets, extra: 1 });
    const message = await waitReply(60, "status");
    expect(message.ok).toBe(false);
    expect(message.code).toBe("UnknownOption");
    send(realm, { kind: "cursor", id: 61, source: { ...source, extra: 1 }, targets });
    const refusedSource = await waitReply(61, "status");
    expect(refusedSource.ok).toBe(false);
    expect(refusedSource.code).toBe("UnknownOption");
    send(realm, {
      kind: "cursor", id: 62, source,
      targets: [{ ...targets[0]!, extra: 1 }],
    });
    const refusedTarget = await waitReply(62, "status");
    expect(refusedTarget.ok).toBe(false);
    expect(refusedTarget.code).toBe("UnknownOption");
    send(realm, { kind: "cursor", id: 63, source: { ...source, kind: "angle" }, targets });
    const kind = await waitReply(63, "status");
    expect(kind.ok).toBe(false);
    expect(kind.code).toBe("InvalidOptions");
    expect(fixture.calls.filter((call) => call.startsWith("volume_cursor"))).toHaveLength(0);
  });

  it("refuses a stale generation on the cursor's source cell and on each target", async () => {
    // AC11. The generation check runs on the source cell and on every
    // target, each before its call.
    const fixture = makeGlue();
    const realm = await bindCell(fixture);
    send(realm, {
      kind: "cursor", id: 64,
      source: { kind: "cell", viewport: 2, generation: 99, series: SERIES, column: 1, row: 3 },
      targets: [{ viewport: 2, generation: 1, series: SERIES }],
    });
    const staleSource = await waitReply(64, "status");
    expect(staleSource.ok).toBe(false);
    expect(staleSource.code).toBe("InvalidValue");
    expect(fixture.calls.filter((call) => call.startsWith("volume_cursor"))).toHaveLength(0);
    send(realm, {
      kind: "cursor", id: 65,
      source: { kind: "point", x: 1, y: 2, z: 3, frame: "-" },
      targets: [{ viewport: 2, generation: 99, series: SERIES }],
    });
    const staleTarget = await waitReply(65, "status");
    expect(staleTarget.ok).toBe(false);
    expect(staleTarget.code).toBe("InvalidValue");
    expect(fixture.calls.filter((call) => call.startsWith("volume_cursor"))).toHaveLength(0);
  });

  it("cursors from a cell and forwards the point and frame with the parsed targets", async () => {
    // AC11. The reply carries the point and frame a cell source names,
    // for the page to forward to /cursor, and each target's fixed
    // record parsed by exact length. A cursor drains no ring, like a
    // refused probe: a pointer's batched moves would flood the ring.
    const fixture = makeGlue();
    const realm = await bindCell(fixture);
    send(realm, {
      kind: "cursor", id: 66,
      source: { kind: "cell", viewport: 2, generation: 1, series: SERIES, column: 1, row: 3 },
      targets: [{ viewport: 2, generation: 1, series: SERIES }],
    });
    const reply = await waitReply(66, "cursor");
    expect(reply).toMatchObject({
      ok: true, residencyId: RESIDENCY, generation: 1,
      point: [10, 20, 30], frame: "2.25.203",
      targets: [{
        residencyId: RESIDENCY, mode: 1, index: 2, horizontal: 0, vertical: 0,
        status: "moved", movedIndex: 4, distanceMm: 1,
        pageX: 1.5, pageY: 3.5, threshold: false, outside: false,
      }],
    });
    expect(fixture.calls).toContain(`volume_cursor_cell:${RESIDENCY}:2:1:3:2`);
    expect(fixture.calls).not.toContain("volume_drain_events");
  });

  it("cursors from a patient point and carries no point or frame of its own", async () => {
    // AC11. The page already holds a point source's point and frame, so
    // the reply carries the targets alone.
    const fixture = makeGlue();
    const realm = await bindCell(fixture);
    send(realm, {
      kind: "cursor", id: 67,
      source: { kind: "point", x: 0.5, y: 1.5, z: 4, frame: "2.25.777" },
      targets: [{ viewport: 2, generation: 1, series: SERIES }],
    });
    const reply = await waitReply(67, "cursor");
    expect(reply.ok).toBe(true);
    expect(reply.point).toBeUndefined();
    expect(reply.frame).toBeUndefined();
    expect(reply.targets).toHaveLength(1);
    expect(fixture.calls).toContain("volume_cursor_point:0.5:1.5:4:2.25.777:2");
  });

  it("answers a refused cursor call in its own reply, naming the refusal", async () => {
    // AC11. The 32-byte refusal record is the probe refusal's own
    // shape, told apart by length.
    const fixture = makeGlue({
      volume_cursor_cell: () => probeRefusalRecord(),
    });
    const realm = await bindCell(fixture);
    send(realm, {
      kind: "cursor", id: 68,
      source: { kind: "cell", viewport: 2, generation: 1, series: SERIES, column: 1, row: 3 },
      targets: [{ viewport: 2, generation: 1, series: SERIES }],
    });
    const reply = await waitReply(68, "cursor");
    expect(reply.ok).toBe(false);
    expect(reply.refusal).toMatchObject({ code: 31, name: "wrong-residency" });
    expect(reply.targets).toEqual([]);
  });

  it("parses the cursor record by exact length", async () => {
    // AC11. A record that is neither the fixed refusal nor the fixed
    // header plus one fixed record per target is refused, so a record
    // that grows silently cannot parse. The 89-byte record is one byte
    // short of one target's 156 and the 157-byte record one byte over it,
    // so a floor that only refuses shorter records fails the second.
    const fixture = makeGlue({
      volume_cursor_point: () => new Uint8Array(89),
    });
    const realm = await bindCell(fixture);
    send(realm, {
      kind: "cursor", id: 69,
      source: { kind: "point", x: 1, y: 2, z: 3, frame: "-" },
      targets: [{ viewport: 2, generation: 1, series: SERIES }],
    });
    const refused = await waitReply(69, "status");
    expect(refused.ok).toBe(false);
    expect(refused.code).toBe("ExportUnavailable");
    const grown = makeGlue({
      // One byte longer than the fixed 156, cut from the fixture's own
      // two-target record so the header and the whole first target are
      // valid and only the length rule can refuse it.
      volume_cursor_point: () => cursorRecord(2).slice(0, 157),
    });
    const grownRealm = await bindCell(grown);
    send(grownRealm, {
      kind: "cursor", id: 70,
      source: { kind: "point", x: 1, y: 2, z: 3, frame: "-" },
      targets: [{ viewport: 2, generation: 1, series: SERIES }],
    });
    const over = await waitReply(70, "status");
    expect(over.ok).toBe(false);
    expect(over.code).toBe("ExportUnavailable");
  });

  it("refuses a cursor record whose residency echo does not name the target's residency", async () => {
    // S3, the lead ruling after slice D review pass 1. Each target's
    // series resolves to a residency before the export runs, and the
    // export's record echoes the residency the cell actually holds. A
    // cell that adopted another series would otherwise answer for that
    // series with the page's echo check the only guard, so the worker
    // refuses the mismatch by name.
    const fixture = makeGlue({
      volume_cursor_cell: () => cursorRecord(1, { residencyId: 999 }),
    });
    const realm = await bindCell(fixture);
    send(realm, {
      kind: "cursor", id: 71,
      source: { kind: "cell", viewport: 2, generation: 1, series: SERIES, column: 1, row: 3 },
      targets: [{ viewport: 2, generation: 1, series: SERIES }],
    });
    const refused = await waitReply(71, "status");
    expect(refused.ok).toBe(false);
    expect(refused.code).toBe("ExportUnavailable");
  });

  it("refuses a point source whose frame is longer than the 64 characters a UI carries", async () => {
    // N2, the lead ruling after slice D review pass 1. PS3.5 Table 6.2-1
    // bounds UI at 64 characters, so a longer frame text is not a UID and
    // the message is refused before any export runs.
    const fixture = makeGlue();
    const realm = await bindCell(fixture);
    send(realm, {
      kind: "cursor", id: 72,
      source: { kind: "point", x: 1, y: 2, z: 3, frame: `2.25.777.${"1".repeat(56)}` },
      targets: [{ viewport: 2, generation: 1, series: SERIES }],
    });
    const refused = await waitReply(72, "status");
    expect(refused.ok).toBe(false);
    expect(refused.code).toBe("InvalidValue");
    expect(fixture.calls.filter((call) => call.startsWith("volume_cursor"))).toHaveLength(0);
  });

  it("resizes the cell's canvas through the per-tier resize export", async () => {
    const fixture = makeGlue();
    const realm = await bindCell(fixture);
    send(realm, { kind: "resize", id: 19, generation: 1, viewport: 2, width: 16, height: 8, dpr: 2 });
    const reply = await waitReply(19, "status");
    expect(reply).toMatchObject({ ok: true, viewport: 2, generation: 1, gpu: 1 });
    expect(fixture.calls).toContain("resizeVolumeCanvas:2:16:8:2");
    send(realm, { kind: "resize", id: 20, generation: 1, viewport: 5, width: 16, height: 8, dpr: 2 });
    const unknown = await waitReply(20, "status");
    expect(unknown.ok).toBe(false);
    expect(unknown.name).toBe("no-cell");
  });

  it("releases the viewport's hold and forwards the released event on the frame's drain", async () => {
    const fixture = makeGlue();
    fixture.nextRing(ringBytes([
      { kind: 7, viewport: 2, payload: refusedPayload(RESIDENCY, 0) },
    ]));
    const realm = await bindCell(fixture);
    send(realm, { kind: "release", id: 21, generation: 1, series: SERIES, viewport: 2 });
    const reply = await waitReply(21, "status");
    expect(reply).toMatchObject({ ok: true, series: SERIES, viewport: 2, released: 1, generation: 1 });
    // S3: the release drains nothing itself. The frame's `status` message
    // is the one drain trigger.
    expect(fixture.calls).not.toContain("volume_drain_events");
    send(realm, { kind: "status", id: 41 });
    const events = await until(
      () => latestEntry((message) => message.kind === "events")?.message,
      "the forwarded released event",
    );
    const list = events.events as Array<Record<string, unknown>>;
    expect(list[0]).toMatchObject({ kind: "released", viewport: 2, residency: RESIDENCY });
  });

  it("pins the refusal vocabulary the ring's codes name", async () => {
    const fixture = makeGlue();
    const realm = await bindCell(fixture);
    const probe = realm.__ocelliVolumeProbe!();
    expect(probe.capacity).toBe(CAPACITY);
    const names = probe.refusalNames;
    expect(names.get(8)).toBe("too-few-slices");
    expect(names.get(22)).toBe("residency-exceeded");
    expect(names.get(31)).toBe("wrong-residency");
    expect(names.get(34)).toBe("capacity");
    expect(names.get(37)).toBe("plane-incomplete");
    expect(names.get(38)).toBe("oversize-plane");
    expect(names.get(40)).toBe("second-interpolant");
    expect(names.get(44)).toBe("file-window-index");
    // N2, review pass 4: 45 is pinned beside the Rust table's own pin, so
    // a renumber on either side goes red here.
    expect(names.get(45)).toBe("device-open");
    // S1, review pass 5: the resize's own refusals stand in the same
    // table, each with its own nonzero code, distinct from the bind's
    // device-open. The pass 6 ruling names every canvas-table rejection
    // the resize can raise, so the table lists every name.
    expect(names.get(46)).toBe("oversize-surface");
    expect(names.get(47)).toBe("device-scale");
    expect(names.get(48)).toBe("tier-c-extent");
    expect(names.get(49)).toBe("viewport-out-of-range");
    expect(names.get(50)).toBe("table-busy");
    expect(names.get(51)).toBe("no-surface");
    expect(names.get(52)).toBe("tier-c-no-device");
    expect(names.get(53)).toBe("empty-extent");
    expect(names.get(54)).toBe("no-render-attachment");
    expect(names.get(55)).toBe("no-present-mode");
    expect(names.get(56)).toBe("no-alpha-mode");
    expect(names.get(57)).toBe("surface-format");
    expect(names.get(58)).toBe("surface-create");
    // N2, review pass 1: the cursor point source's UID over 64 bytes,
    // beside the Rust table's own pin and the 20-byte refusal name field.
    expect(names.get(59)).toBe("cursor-uid-too-long");
    // F-253's slab refusals, each with its own code from 60, after F-252's
    // cursor code 59, AC23's vocabulary row: the thickness and normal leave
    // the level lump's 28 for their own codes, and every admission refusal
    // answers for itself.
    expect(names.get(60)).toBe("slab-thickness");
    expect(names.get(61)).toBe("slab-normal");
    expect(names.get(62)).toBe("slab-extent");
    expect(names.get(63)).toBe("slab-budget");
    expect(names.get(64)).toBe("slab-blend");
    expect(names.get(65)).toBe("slab-capacity");
    expect(names.get(66)).toBe("slab-incomplete");
    expect(names.get(67)).toBe("slab-probe");
    // F-314: a VOI LUT Sequence refuses the volume route by name.
    expect(names.get(100)).toBe("voi-lut-sequence");
  });

  it("answers every code in REFUSAL_NAMES exactly once", async () => {
    // A Map literal swallows a duplicated code key, so the live map cannot
    // fail this check. The row reads the table's own entries out of the
    // worker source instead, the parse-based scan, so two features
    // claiming one code go red here rather than answering a mixed
    // vocabulary to whichever reader arrives second.
    const source = readFileSync(new URL("./volume-worker.js", import.meta.url), "utf8");
    const table = source.slice(
      source.indexOf("const REFUSAL_NAMES = new Map(["),
      source.indexOf("]);", source.indexOf("const REFUSAL_NAMES = new Map([")),
    );
    const codes = [...table.matchAll(/\[(\d+), "/g)].map((match) => match[1]);
    expect(codes.length).toBeGreaterThan(0);
    expect(new Set(codes).size).toBe(codes.length);
  });

  it("answers a wasm trap with the numeric code and poisons the worker", async () => {
    const fixture = makeGlue({
      volume_construct: () => {
        throw new WebAssembly.RuntimeError("synthetic trap");
      },
    });
    const realm = await bindCell(fixture);
    send(realm, { kind: "construct", id: 22, generation: 1, series: SERIES, viewport: 2 });
    const trap = await until(
      () => latestEntry((message) => message.kind === "trap")?.message,
      "the trap reply",
    );
    expect(trap.code).toBe(PANIC_FALLBACK);
    const before = fixture.calls.length;
    send(realm, { kind: "construct", id: 23, generation: 1, series: SERIES, viewport: 2 });
    await until(
      () => selfPosts.filter((entry) => entry.message.kind === "trap").length === 2,
      "the second trap reply",
    );
    expect(fixture.calls.length).toBe(before);
  });
});
