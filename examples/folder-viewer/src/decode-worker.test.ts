/**
 * The decode worker's protocol contract, exercised in a mocked worker realm.
 *
 * F-202 Scope item 2. The actual worker module is imported for its side
 * effects: it binds `self.onmessage` in this stubbed realm, exactly as a real
 * worker realm binds it. The five leaf library URLs the worker imports are
 * aliased to the real `@ocelli/core` sources through `vi.importActual`, so
 * `holdSessionBytes`, `exportDecodedFrame`, `transferredFrameMessage`,
 * `readPanicRecord`, `loadCore` and `refuseUnknownOptions` are the landed
 * implementations, not test doubles. The decode glue is a namespace this test
 * owns, shaped like the wasm-pack web glue: a default initialiser returning
 * the instance exports and the named wrapper exports beside it. The mocked
 * native surface carries no real wasm and no `WebAssembly.Memory`: its memory
 * is a plain `ArrayBuffer` holder that nothing can grow, so no view over
 * wasm linear memory is built anywhere in this file and the eslint allowance
 * list is untouched.
 *
 * The 76-byte facts record, the transfer lists and the call ordering are
 * transcribed from the approved plan before the implementation was written.
 * The record offsets are Scope item 1's table, the refusal codes are the
 * native `RemoteError` vocabulary of `crates/ocelli-wasm/src/remote.rs`, and
 * the frame message and its `HandoffMeta` are the landed `bulk.ts` types.
 *
 * A thrown `WebAssembly.RuntimeError` from a mocked export is unit evidence
 * for the trap path only. The real wasm trap on the instance holding the
 * staged body is AC25's browser case and stays open in the later slices.
 *
 * The release fixtures transcribe the approved Coordinator decode release
 * bridge amendment: ownership is an active stage or an outstanding ticket,
 * the captured generation must match before any native call, only a native
 * return of 1 confirms the drop, and a true no-op initializes nothing.
 */

/// <reference lib="webworker" />

import { beforeEach, describe, expect, it, vi } from "vitest";
import { readFileSync } from "node:fs";
import { CONFORMANCE_SCOPE } from "../../../packages/core/src/conformance.js";

/** The exact leaf URLs the worker imports, and the glue URL it lazy-loads. */
const BULK_URL = "/lib/ocelli-core/bulk.js";
const PANIC_URL = "/lib/ocelli-core/panic.js";
const LOAD_URL = "/lib/ocelli-core/load.js";
const OPTIONS_URL = "/lib/ocelli-core/options.js";
const ERROR_URL = "/lib/ocelli-core/ocelli-error.js";
const GLUE_URL = "/lib/ocelli-wasm-decode/ocelli_wasm.js";
const WAVEFORM_GLUE_URL = "/lib/ocelli-wasm-waveform/ocelli_wasm.js";
const CHECKS_GLUE_URL = "/lib/ocelli-wasm-checks/ocelli_wasm.js";
const CONFORMANCE_URL = "/lib/ocelli-core/conformance.js";

/** The worker module, imported through a plain string variable so the raw
 * JavaScript file needs no declaration stub in this slice. */
const WORKER_URL: string = "./decode-worker.js";

/** Fixture geometry and slot addresses. All identities are synthetic. */
const BODY_BYTES = 32;
const SLOT_PTR = 1024;
const SAMPLE_PTR = 4096;
const FACTS_PTR = 8192;
const ASPECT_PTR = 12288;
// F-247. The mask wire's fixture address, inside the 64 KiB test memory
// and clear of the panic record's 528 bytes at PANIC_PTR, so a masked
// decode fixture never overwrites the panic record region (review pass 1,
// N2).
const MASK_PTR = 32768;
/** F-300. Where the mocked instance writes a VOI LUT item's wire. */
const VOI_LUT_PTR = 36864;
const ASPECT = { rowStep: 2, columnStep: 1, source: 2, status: 0, sourceFrame: 0, duplicates: 1 };
const PANIC_PTR = 16384;
const MEMORY_BYTES = 65536;
const RECORD_BYTES = 76;
const PANIC_RECORD_BYTES = 528;
const TICKET = 7;
const FRAMES = 3;
const SAMPLE_LEN = 16;
const IDENTITY = {
  boundary: "test-boundary",
  study: "1.2.840.10008.5.1.4.1.1.1",
  series: "1.2.840.10008.5.1.4.1.1.2",
  instance: "1.2.840.10008.5.1.4.1.1.3",
} as const;

/** The identity subset a decode message may carry. Only `stage` carries the
 * multipart boundary, and the worker's decode allowlist deliberately
 * excludes it, so decode fixtures spread this triple instead of the full
 * stage identity. */
const DECODE_IDENTITY = {
  study: IDENTITY.study,
  series: IDENTITY.series,
  instance: IDENTITY.instance,
} as const;

/** The parsed facts object the approved record layout must produce. */
const EXPECTED_FACTS = {
  kind: 0,
  columns: 4,
  rows: 1,
  frames: FRAMES,
  sampleLen: SAMPLE_LEN,
  windowCenter: 40,
  windowWidth: 400,
  windowFn: 0,
  windowSource: 0,
  windowIndex: 0,
  invert: 0,
  icc: 0,
  iccKind: 0,
  content: 0x0102030405060708n,
  series: 0x1122334455667788n,
  parseCount: 1,
  presentation: "none",
};

interface WorkerRealm {
  onmessage: ((event: MessageEvent) => void) | null;
}

interface SelfPost {
  message: Record<string, unknown>;
  transfer: Transferable[] | undefined;
}

interface PortCall {
  message: Record<string, unknown>;
  transfer: Transferable[];
}

interface GlueConfig {
  frames?: number;
  sampleLen?: number;
  factsRecord?: Uint8Array;
  sampleBytes?: Uint8Array;
  panicRecord?: Uint8Array;
  withProbeTrigger?: boolean;
  probeTraps?: boolean;
  stageBody?: (ticket: number, len: number) => number;
  decodeStaged?: (frame: number) => number;
  releaseBody?: () => number;
  releaseBulk?: (ticket: number) => number;
  alloc?: (length: number) => number;
  bulkTicket?: () => number;
  stagePresets?: () => unknown;
  stageKind?: () => unknown;
  waveformFinish?: () => number;
  waveformGetPointer?: () => number;
  waveformPointer?: number;
  waveformBytes?: Uint8Array;
  aspectRecord?: Uint8Array;
  aspectLength?: number;
  aspectPointer?: number;
  aspectRead?: (frame: number, memory: { buffer: ArrayBuffer }) => void;
  /** F-247. The mask wire bytes the fake decode writes at MASK_PTR. */
  maskBytes?: Uint8Array;
  /** F-300. The VOI LUT wire bytes the fake decode writes at VOI_LUT_PTR. */
  voiLutBytes?: Uint8Array;
}

interface GlueFixture {
  glue: Record<string, unknown>;
  calls: string[];
  inits: () => number;
}

/**
 * The 76-byte facts record, written bytewise at the approved offsets.
 * The two u64 fields sit at 52 and 60, which are not 8-aligned.
 */
function factsRecordBytes(overrides: Record<string, number> = {}): Uint8Array {
  const bytes = new Uint8Array(RECORD_BYTES);
  const view = new DataView(bytes.buffer);
  const u32 = (offset: number, value: number) => view.setUint32(offset, value, true);
  u32(0, overrides.kind ?? 0);
  u32(4, overrides.columns ?? 4);
  u32(8, overrides.rows ?? 1);
  u32(12, overrides.frames ?? FRAMES);
  u32(16, overrides.sampleLen ?? SAMPLE_LEN);
  view.setFloat32(20, overrides.windowCenter ?? 40, true);
  view.setFloat32(24, overrides.windowWidth ?? 400, true);
  u32(28, overrides.windowFn ?? 0);
  u32(32, overrides.invert ?? 0);
  u32(36, overrides.windowSource ?? 0);
  u32(40, overrides.windowIndex ?? 0);
  u32(44, overrides.icc ?? 0);
  u32(48, overrides.iccKind ?? 0);
  view.setBigUint64(52, 0x0102030405060708n, true);
  view.setBigUint64(60, 0x1122334455667788n, true);
  u32(68, overrides.parseCount ?? 1);
  u32(72, overrides.reserved ?? 0);
  return bytes;
}

/** Four little-endian f32 modality samples for the 4 by 1 kind 0 record. */
function sampleBytes(): Uint8Array {
  const bytes = new Uint8Array(SAMPLE_LEN);
  const view = new DataView(bytes.buffer);
  view.setFloat32(0, -160, true);
  view.setFloat32(4, -60, true);
  view.setFloat32(8, 40, true);
  view.setFloat32(12, 240, true);
  return bytes;
}

/** A panic record the mocked instance has already written, HLD section 23. */
function panicRecordBytes(code: number, message: string): Uint8Array {
  const bytes = new Uint8Array(PANIC_RECORD_BYTES);
  const view = new DataView(bytes.buffer);
  view.setUint32(0, 0x3150434f, true);
  view.setUint32(4, 1, true);
  view.setUint32(8, code, true);
  const encoded = new TextEncoder().encode(message);
  view.setUint32(12, encoded.byteLength, true);
  bytes.set(encoded, 16);
  return bytes;
}

/**
 * The mocked decode glue. Its exports record their call order in `calls`,
 * which is the witness for staging order, trap silence and cache reads. The
 * default decode writes the fixture record and samples into the backing at
 * the fixed addresses before returning the sample length, exactly what the
 * real route's pre-sized buffers do.
 */
function makeGlue(config: GlueConfig = {}): GlueFixture {
  const backing = new ArrayBuffer(MEMORY_BYTES);
  const memory = { buffer: backing };
  const calls: string[] = [];
  let inits = 0;
  const write = (ptr: number, bytes: Uint8Array) => {
    new Uint8Array(backing, ptr, bytes.byteLength).set(bytes);
  };
  if (config.panicRecord !== undefined) {
    write(PANIC_PTR, config.panicRecord);
  }
  write(24576, config.waveformBytes ?? Uint8Array.from([87,70,77,49,4,0,0,0,32,32,32,32]));
  const glue: Record<string, unknown> = {
    memory,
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
    alloc: (len: number) => {
      calls.push(`alloc:${len}`);
      return config.alloc === undefined ? SLOT_PTR : config.alloc(len);
    },
    bulk_ticket: () => {
      calls.push("bulk_ticket");
      return config.bulkTicket === undefined ? TICKET : config.bulkTicket();
    },
    release_bulk: (ticket: number) => {
      calls.push(`release_bulk:${ticket}`);
      return config.releaseBulk === undefined ? 1 : config.releaseBulk(ticket);
    },
    release_body: () => {
      calls.push("release_body");
      return config.releaseBody === undefined ? 1 : config.releaseBody();
    },
    stage_body:
      config.stageBody ??
      ((ticket: number, len: number) => {
        calls.push(`stage_body:${ticket}:${len}`);
        return config.frames ?? FRAMES;
      }),
    stage_kind: () => { calls.push("stage_kind"); return config.stageKind === undefined ? 0 : config.stageKind(); },
    stage_presets_json: () => {
      calls.push("stage_presets_json");
      return config.stagePresets === undefined ? "[]" : config.stagePresets();
    },
    decode_staged:
      config.decodeStaged ??
      ((frame: number) => {
        calls.push(`decode_staged:${frame}`);
        if (frame >= FRAMES) throw "frame";
        write(FACTS_PTR, config.factsRecord ?? factsRecordBytes());
        write(SAMPLE_PTR, config.sampleBytes ?? sampleBytes());
        if (config.maskBytes !== undefined) write(MASK_PTR, config.maskBytes);
        if (config.voiLutBytes !== undefined) write(VOI_LUT_PTR, config.voiLutBytes);
        return config.sampleLen ?? SAMPLE_LEN;
      }),
    sample_ptr: () => {
      calls.push("sample_ptr");
      return SAMPLE_PTR;
    },
    display_aspect_staged: (frame: number) => {
      calls.push(`display_aspect_staged:${frame}`);
      const bytes = Uint8Array.from([0,0,0,0,0,0,0,64,0,0,0,0,0,0,240,63,2,0,0,0,0,0,0,0,0,0,0,0,1,0,0,0]);
      new DataView(bytes.buffer).setUint32(24, frame, true);
      write(ASPECT_PTR, config.aspectRecord ?? bytes);
      config.aspectRead?.(frame, memory);
      return config.aspectLength ?? 32;
    },
    display_aspect_ptr: () => { calls.push("display_aspect_ptr"); return config.aspectPointer ?? ASPECT_PTR; },
    facts_ptr: () => {
      calls.push("facts_ptr");
      return FACTS_PTR;
    },
    // F-247. The mask wire's pointer and length. The default fixture's
    // frames carry no mask, so the length is 0 and the copy-out is skipped;
    // a mask config writes the wire bytes at MASK_PTR and names their
    // length.
    mask_ptr: () => {
      calls.push("mask_ptr");
      return MASK_PTR;
    },
    mask_len: () => {
      calls.push("mask_len");
      return config.maskBytes?.byteLength ?? 0;
    },
    // F-300. The VOI LUT wire's pointer and length, 0 for a frame whose
    // record does not name an item.
    voi_lut_ptr: () => {
      calls.push("voi_lut_ptr");
      return VOI_LUT_PTR;
    },
    voi_lut_len: () => {
      calls.push("voi_lut_len");
      return config.voiLutBytes?.byteLength ?? 0;
    },
  };
  if (config.withProbeTrigger === true) {
    let probeCalls = 0;
    glue.panic_probe_trigger = () => {
      probeCalls += 1;
      calls.push("panic_probe_trigger");
      // The armed trap fires from the second arming call onward, so the
      // first staged instance displays and the trap takes the replacement.
      if (config.probeTraps === true && probeCalls > 1) {
        throw new WebAssembly.RuntimeError("armed probe");
      }
    };
  }
  return { glue, calls, inits: () => inits };
}

/** The realm stand-in the worker binds its handler to. */
function realmSelf(): WorkerRealm {
  return self as unknown as WorkerRealm;
}

/** The per-test collector the stubbed realm's postMessage pushes into. */
let selfPosts: SelfPost[] = [];

async function boot(glue: Record<string, unknown>, pendingLibrary?: (realm: WorkerRealm) => void, generationSeed?: number, checks: Record<string, unknown> = {}): Promise<WorkerRealm> {
  vi.resetModules();
  selfPosts = [];
  vi.doMock(BULK_URL, async () => {
    pendingLibrary?.(self as unknown as WorkerRealm);
    return await vi.importActual("../../../packages/core/src/bulk.js");
  });
  vi.doMock(PANIC_URL, async () => await vi.importActual("../../../packages/core/src/panic.js"));
  vi.doMock(LOAD_URL, async () => await vi.importActual("../../../packages/core/src/load.js"));
  vi.doMock(OPTIONS_URL, async () => await vi.importActual("../../../packages/core/src/options.js"));
  vi.doMock(ERROR_URL, async () => await vi.importActual("../../../packages/core/src/ocelli-error.js"));
  vi.doMock(GLUE_URL, () => glue);
  vi.doMock(WAVEFORM_GLUE_URL, () => waveformOwners.get(glue) ?? {});
  vi.doMock(CHECKS_GLUE_URL, () => checks);
  vi.doMock(CONFORMANCE_URL, async () => await vi.importActual("../../../packages/core/src/conformance.js"));
  vi.stubGlobal("self", {
    onmessage: null,
    postMessage: (message: unknown, transfer?: Transferable[]) => {
      selfPosts.push({ message: message as Record<string, unknown>, transfer });
    },
    addEventListener: () => undefined,
    removeEventListener: () => undefined,
  });
  if (generationSeed === undefined) await import(WORKER_URL);
  else {
    // Actual full worker source, with ONLY its otherwise unreachable lifetime
    // counter seed and module loading supplied by this isolated test realm.
    // No production hook/export and no billions-of-stages fake benchmark.
    let source = readFileSync(new URL("./decode-worker.js", import.meta.url), "utf8");
    const start = source.indexOf("const [bulkModule, panicModule, loadModule, optionsModule, errorModule] = await Promise.all([");
    const end = source.indexOf("]);", start) + 3;
    expect(start).toBeGreaterThan(0); expect(end).toBeGreaterThan(start);
    source = source.slice(0, start) + "const [bulkModule, panicModule, loadModule, optionsModule, errorModule] = suppliedModules;" + source.slice(end);
    expect(source).toContain("let generation = 0;");
    source = source.replace("let generation = 0;", `let generation = ${generationSeed};`)
      .replace("glue = await import(/* @vite-ignore */ GLUE_URL);", "glue = suppliedGlue;");
    const modules = await Promise.all([vi.importActual("../../../packages/core/src/bulk.js"), vi.importActual("../../../packages/core/src/panic.js"),
      vi.importActual("../../../packages/core/src/load.js"), vi.importActual("../../../packages/core/src/options.js"), vi.importActual("../../../packages/core/src/ocelli-error.js")]);
    const AsyncFunction = Object.getPrototypeOf(async () => undefined).constructor as new (...args: string[]) => (...args: unknown[]) => Promise<void>;
    await new AsyncFunction("suppliedModules", "suppliedGlue", source)(modules, glue);
  }
  const realm = realmSelf();
  expect(realm.onmessage).toBeTypeOf("function");
  return realm;
}

function send(realm: WorkerRealm, data: unknown): void {
  realm.onmessage?.(new MessageEvent("message", { data }));
}

function makePort(): { calls: PortCall[]; port: unknown } {
  const calls: PortCall[] = [];
  return {
    calls,
    port: {
      postMessage: (message: unknown, transfer?: Transferable[]) => {
        calls.push({ message: message as Record<string, unknown>, transfer: transfer ?? [] });
      },
    },
  };
}

/** The stage message the page sends, with optional field overrides. */
function stageMessage(overrides: Record<string, unknown> = {}): Record<string, unknown> {
  return { kind: "stage", id: 1, body: new ArrayBuffer(BODY_BYTES), ...IDENTITY, ...overrides };
}

/** The release message the page sends, with optional field overrides. */
function releaseMessage(overrides: Record<string, unknown> = {}): Record<string, unknown> {
  return { kind: "release", id: 2, generation: 1, ...overrides };
}

async function waitReply(id: number, kind: string): Promise<Record<string, unknown>> {
  return vi.waitFor(() => {
    const found = selfPosts.find(
      (entry) => entry.message.kind === kind && entry.message.id === id,
    );
    expect(found).toBeDefined();
    return found!.message;
  });
}

/** The nth plain trap message, which carries no correlation id. */
async function waitTrap(nth: number): Promise<Record<string, unknown>> {
  return vi.waitFor(() => {
    const found = selfPosts.filter((entry) => entry.message.kind === "trap");
    expect(found.length).toBeGreaterThanOrEqual(nth);
    return found[nth - 1]!.message;
  });
}

/** The refusal reply carrying `code`, optionally narrowed to one
 * correlation id, because one test can accrue several refusals with the
 * same code and `find` stops at the first. */
async function waitRefusal(code: string, id?: number): Promise<Record<string, unknown>> {
  return vi.waitFor(() => {
    const found = selfPosts.find(
      (entry) =>
        entry.message.kind === "status" &&
        entry.message.ok === false &&
        entry.message.code === code &&
        (id === undefined || entry.message.id === id),
    );
    expect(found).toBeDefined();
    return found!.message;
  });
}

/** Stage once through a bound port and wait for the ok reply. */
async function bootStaged(
  fixture: GlueFixture,
  id = 1,
  checks?: Record<string, unknown>,
): Promise<{ realm: WorkerRealm; port: unknown; portCalls: PortCall[] }> {
  const made = makePort();
  const realm = await boot(fixture.glue, undefined, undefined, checks);
  send(realm, stageMessage({ id, port: made.port }));
  const reply = await waitReply(id, "status");
  expect(reply.ok).toBe(true);
  expect(reply.staged).toBe(true);
  return { realm, port: made.port, portCalls: made.calls };
}

/** True when any ArrayBuffer or typed-array view rides the value tree. */
function containsBuffer(value: unknown): boolean {
  if (value instanceof ArrayBuffer || ArrayBuffer.isView(value)) return true;
  if (value === null || typeof value !== "object") return false;
  return Object.values(value).some(containsBuffer);
}

beforeEach(() => {
  selfPosts = [];
});

describe("the decode worker's staged decode path", () => {
  it("stages once and decodes repeated frames from the staged instance", async () => {
    const fixture = makeGlue();
    const { realm, portCalls } = await bootStaged(fixture);
    for (const frame of [0, 1, 2]) {
      send(realm, { kind: "decode", generation: 1, id: 10 + frame, frame, ...DECODE_IDENTITY });
      const facts = await waitReply(10 + frame, "facts");
      expect(facts.facts).toEqual(EXPECTED_FACTS);
    }
    // One body copy, one ticket, one bounded parse, three frame decodes.
    expect(fixture.calls.slice(0, 8)).toEqual([
      "install_panic_hook",
      "panic_record_ptr",
      "panic_record_len",
      `alloc:${BODY_BYTES}`,
      "bulk_ticket",
      `stage_body:${TICKET}:${BODY_BYTES}`,
      "stage_kind",
      "stage_presets_json",
    ]);
    expect(fixture.calls.slice(8)).toEqual([
      "decode_staged:0",
      "sample_ptr",
      "facts_ptr",
      "mask_ptr",
      "mask_len",
      "voi_lut_ptr",
      "voi_lut_len",
      "display_aspect_staged:0",
      "display_aspect_ptr",
      "decode_staged:1",
      "sample_ptr",
      "facts_ptr",
      "mask_ptr",
      "mask_len",
      "voi_lut_ptr",
      "voi_lut_len",
      "display_aspect_staged:1",
      "display_aspect_ptr",
      "decode_staged:2",
      "sample_ptr",
      "facts_ptr",
      "mask_ptr",
      "mask_len",
      "voi_lut_ptr",
      "voi_lut_len",
      "display_aspect_staged:2",
      "display_aspect_ptr",
    ]);
    // Every frame reached the render side on the port and the page on self.
    expect(portCalls).toHaveLength(6);
  });

  it("parses the facts record at the approved offsets with the unaligned u64 fields as BigInt", async () => {
    const fixture = makeGlue({
      factsRecord: factsRecordBytes({
        windowFn: 1,
        windowSource: 1,
        windowIndex: 0xffff_ffff,
        invert: 1,
        icc: 2,
        iccKind: 9,
      }),
    });
    const { realm } = await bootStaged(fixture);
    send(realm, { kind: "decode", generation: 1, id: 2, frame: 0, ...DECODE_IDENTITY });
    const reply = await waitReply(2, "facts");
    expect(reply.facts).toEqual({
      kind: 0,
      columns: 4,
      rows: 1,
      frames: FRAMES,
      sampleLen: SAMPLE_LEN,
      windowCenter: 40,
      windowWidth: 400,
      windowFn: 1,
      windowSource: 1,
      windowIndex: 0xffff_ffff,
      invert: 1,
      icc: 2,
      iccKind: 9,
      content: 0x0102030405060708n,
      series: 0x1122334455667788n,
      parseCount: 1,
      presentation: "none",
    });
    const facts = reply.facts as { content: bigint; series: bigint };
    expect(typeof facts.content).toBe("bigint");
    expect(typeof facts.series).toBe("bigint");
  });

  it("admits the refused automatic window source and relays its no-window disposition", async () => {
    // AC36. window_source 2 is the image's own window refused, the local
    // route's window refusal with the no-window disposition: centre 0,
    // width 0, window_fn LINEAR and the automatic index. The samples still
    // transfer, so the page can apply a request window to them, and the
    // parse admits the code and relays the record's fields whole.
    const fixture = makeGlue({
      factsRecord: factsRecordBytes({
        windowSource: 2,
        windowCenter: 0,
        windowWidth: 0,
        windowIndex: 0xffff_ffff,
      }),
    });
    const { realm } = await bootStaged(fixture);
    send(realm, { kind: "decode", generation: 1, id: 2, frame: 0, ...DECODE_IDENTITY });
    const reply = await waitReply(2, "facts");
    expect(reply.facts).toMatchObject({
      windowSource: 2,
      windowCenter: 0,
      windowWidth: 0,
      windowIndex: 0xffff_ffff,
    });
  });

  it("admits the range window source and relays its LINEAR_EXACT window, F-300", async () => {
    // F-300 AC3's record: window_source 3, centre 74.5, width 149,
    // window_fn 1 (LINEAR_EXACT) and the automatic index.
    const fixture = makeGlue({
      factsRecord: factsRecordBytes({
        windowSource: 3,
        windowCenter: 74.5,
        windowWidth: 149,
        windowFn: 1,
        windowIndex: 0xffff_ffff,
      }),
    });
    const { realm, portCalls } = await bootStaged(fixture);
    send(realm, { kind: "decode", generation: 1, id: 2, frame: 0, ...DECODE_IDENTITY });
    const reply = await waitReply(2, "facts");
    expect(reply.facts).toMatchObject({ windowSource: 3, windowCenter: 74.5, windowWidth: 149, windowFn: 1 });
    expect(portCalls).toHaveLength(2);
    // No item, so the frame message carries no VOI LUT field.
    expect(Object.hasOwn(portCalls[0]!.message, "voiLut")).toBe(false);
  });

  it("carries a VOI LUT item's wire on the frame message and refuses a mismatch by name, F-300", async () => {
    // F-300 AC9's record: window_source 5, no window. The wire is AC6's
    // 8-bit item, PS3.3 C.11.2.1.1: declared count 4, first mapped -2,
    // 8 bits, n 4, then the f32 values 0, 85, 170, 255, 16 + 16 bytes.
    const wire = Uint8Array.from([
      4, 0, 0, 0, 0xfe, 0xff, 0xff, 0xff, 8, 0, 0, 0, 4, 0, 0, 0,
      0, 0, 0, 0, 0, 0, 0xaa, 0x42, 0, 0, 0x2a, 0x43, 0, 0, 0x7f, 0x43,
    ]);
    const lutRecord = factsRecordBytes({ windowSource: 5, windowCenter: 0, windowWidth: 0, windowIndex: 0xffff_ffff });
    const item = makeGlue({ factsRecord: lutRecord, voiLutBytes: wire });
    const itemBoot = await bootStaged(item);
    send(itemBoot.realm, { kind: "decode", generation: 1, id: 2, frame: 0, ...DECODE_IDENTITY });
    const reply = await waitReply(2, "facts");
    expect(reply.facts).toMatchObject({ windowSource: 5, windowCenter: 0, windowWidth: 0 });
    const framePost = itemBoot.portCalls[0];
    const voiLut = framePost!.message.voiLut as ArrayBuffer | undefined;
    expect(voiLut).toBeInstanceOf(ArrayBuffer);
    expect(new Uint8Array(voiLut!)).toEqual(wire);
    const transfer = framePost!.transfer as ArrayBuffer[];
    expect(transfer).toHaveLength(2);
    expect(transfer[1]).toBe(voiLut);
    expect(Object.hasOwn(itemBoot.portCalls[1]!.message.facts as object, "voiLut")).toBe(false);

    // A code 5 record with no wire, and a wire beside any other record,
    // are refused by name and publish nothing.
    for (const config of [{ factsRecord: lutRecord }, { voiLutBytes: wire }]) {
      const fixture = makeGlue(config);
      const { realm, portCalls } = await bootStaged(fixture);
      selfPosts = [];
      send(realm, { kind: "decode", generation: 1, id: 2, frame: 0, ...DECODE_IDENTITY });
      expect(await waitRefusal("voi-lut")).toMatchObject({ id: 2 });
      expect(portCalls).toHaveLength(0);
    }
  });

  it("maps the presentation notice code to the plain facts token, F-247", async () => {
    // Code 1 is the absent shutter display value, C.7.6.11's undefined
    // case, and the facts object carries it as the plain token string.
    const absent = makeGlue({ factsRecord: factsRecordBytes({ reserved: 1 }) });
    const absentRealm = await bootStaged(absent);
    send(absentRealm.realm, { kind: "decode", generation: 1, id: 2, frame: 0, ...DECODE_IDENTITY });
    const absentReply = await waitReply(2, "facts");
    expect((absentReply.facts as { presentation: string }).presentation).toBe("absent-value");

    // Code 8 is a reader refusal the known tokens do not name, its own
    // `refused-reader` token (review pass 1, S4), never the session's
    // refused-wire token.
    const refused = makeGlue({ factsRecord: factsRecordBytes({ reserved: 8 }) });
    const refusedRealm = await bootStaged(refused);
    send(refusedRealm.realm, { kind: "decode", generation: 1, id: 2, frame: 0, ...DECODE_IDENTITY });
    const refusedReply = await waitReply(2, "facts");
    expect((refusedReply.facts as { presentation: string }).presentation).toBe("refused-reader");
  });

  it("sends the exact section 24 frame message on the port and no buffer to the page", async () => {
    const fixture = makeGlue();
    const { realm, portCalls } = await bootStaged(fixture);
    send(realm, { kind: "decode", generation: 1, id: 2, frame: 1, ...DECODE_IDENTITY });
    await waitReply(2, "facts");
    expect(portCalls).toHaveLength(2);
    const [framePost, factsPost] = portCalls;
    expect(framePost!.message).toEqual({
      kind: "frame",
      frameId: 1,
      buffer: expect.any(ArrayBuffer),
      meta: { series: 1, instance: 1, frame: 1, bytes: SAMPLE_LEN },
    });
    const buffer = framePost!.message.buffer as ArrayBuffer;
    expect(buffer.byteLength).toBe(SAMPLE_LEN);
    // The transfer list is exactly the frame buffer, the same object.
    expect(framePost!.transfer).toEqual([buffer]);
    expect(framePost!.message.buffer).toBe(buffer);
    // The facts message on the port is plain data with no transfer list.
    expect(factsPost!.message).toMatchObject({ kind: "facts", id: 2, frame: 1 });
    expect(factsPost!.transfer).toEqual([]);
    // Nothing on the page channel carries pixels or any buffer at all.
    for (const entry of selfPosts) {
      expect(containsBuffer(entry.message)).toBe(false);
      expect(entry.transfer).toBeUndefined();
    }
  });

  it("carries the frame's mask on the frame message and omits it when the length is 0, F-247", async () => {
    // A masked frame: the wire bytes the fake decode writes at MASK_PTR,
    // the 46-byte AC12 shape, a 44-byte header then one two-byte plane.
    const wire = new Uint8Array(46);
    new DataView(wire.buffer).setUint32(0, 4, true);
    new DataView(wire.buffer).setUint32(4, 4, true);
    new DataView(wire.buffer).setUint32(8, 1, true);
    wire[44] = 0x01;
    const masked = makeGlue({ maskBytes: wire });
    const maskedBoot = await bootStaged(masked);
    send(maskedBoot.realm, { kind: "decode", generation: 1, id: 2, frame: 0, ...DECODE_IDENTITY });
    await waitReply(2, "facts");
    const framePost = maskedBoot.portCalls[0];
    const mask = framePost!.message.mask as ArrayBuffer | undefined;
    expect(mask).toBeInstanceOf(ArrayBuffer);
    expect(mask!.byteLength).toBe(46);
    expect(new Uint8Array(mask!)).toEqual(wire);
    // The mask buffer joins the transfer list beside the frame buffer.
    const transfer = framePost!.transfer as ArrayBuffer[];
    expect(transfer).toHaveLength(2);
    expect(transfer[1]).toBe(mask);
    // The facts object carries the notice token and never the mask.
    const factsReply = maskedBoot.portCalls[1];
    expect((factsReply!.message.facts as { presentation: string }).presentation).toBe("none");
    expect(Object.hasOwn(factsReply!.message.facts as object, "mask")).toBe(false);

    // An unmasked frame omits the field whole: no mask key, no extra
    // transfer entry.
    const plain = makeGlue();
    const plainBoot = await bootStaged(plain);
    send(plainBoot.realm, { kind: "decode", generation: 1, id: 2, frame: 0, ...DECODE_IDENTITY });
    await waitReply(2, "facts");
    const plainFrame = plainBoot.portCalls[0];
    expect(Object.hasOwn(plainFrame!.message, "mask")).toBe(false);
    expect(plainFrame!.transfer).toHaveLength(1);
  });

  it("answers a facts request from the kept table with no decode, export or sample copy", async () => {
    const fixture = makeGlue();
    const { realm } = await bootStaged(fixture);
    send(realm, { kind: "decode", generation: 1, id: 2, frame: 0, ...DECODE_IDENTITY });
    const decoded = await waitReply(2, "facts");
    const callsAfterDecode = fixture.calls.length;
    send(realm, { kind: "facts", id: 3, frame: 0 });
    const cached = await waitReply(3, "facts");
    // Not one export call: the kept record answers the request.
    expect(fixture.calls.length).toBe(callsAfterDecode);
    // The same parsed object is republished, not a re-parse.
    expect(cached.facts).toBe(decoded.facts);
  });

  it("releases the staged body on a replacement stage and invalidates the kept facts", async () => {
    const fixture = makeGlue();
    const { realm } = await bootStaged(fixture);
    send(realm, { kind: "decode", generation: 1, id: 2, frame: 0, ...DECODE_IDENTITY });
    await waitReply(2, "facts");
    send(realm, stageMessage({ id: 3, body: new ArrayBuffer(BODY_BYTES) }));
    const replacement = await waitReply(3, "status");
    expect(replacement.ok).toBe(true);
    expect(replacement.generation).toBe(2);
    // The legitimate replacement runs release_body after the first stage's
    // entries and before the second stage's hold.
    const allocIndexes = fixture.calls
      .map((call, index) => (call.startsWith("alloc:") ? index : -1))
      .filter((index) => index >= 0);
    const releaseAt = fixture.calls.indexOf("release_body");
    expect(allocIndexes.length).toBe(2);
    expect(releaseAt).toBeGreaterThan(allocIndexes[0]!);
    expect(releaseAt).toBeLessThan(allocIndexes[1]!);
    send(realm, { kind: "facts", id: 4, frame: 0 });
    expect(await waitRefusal("frame")).toMatchObject({ id: 4 });
    send(realm, { kind: "decode", generation: 2, id: 5, frame: 0, ...DECODE_IDENTITY });
    const fresh = await waitReply(5, "facts");
    expect(fresh.generation).toBe(2);
  });

  it("keeps the worker usable after an ordinary named refusal and releases the held slot on the next stage", async () => {
    let stageCalls = 0;
    const fixture = makeGlue({
      stageBody: (ticket: number, len: number) => {
        stageCalls += 1;
        if (stageCalls === 1) throw "wrong-uid";
        fixture.calls.push(`stage_body:${ticket}:${len}`);
        return FRAMES;
      },
    });
    const made = makePort();
    const realm = await boot(fixture.glue);
    send(realm, stageMessage({ id: 1 }));
    expect(await waitRefusal("wrong-uid", 1)).toMatchObject({ id: 1, ok: false });
    // The held slot survives the refusal, native preserve semantics.
    expect(fixture.calls.some((call) => call.startsWith("release_bulk"))).toBe(false);
    // The retry is the stage that binds the section 24 port, so the
    // successful decode it enables can publish the handoff.
    send(realm, stageMessage({ id: 2, port: made.port }));
    expect(await waitReply(2, "status")).toMatchObject({ ok: true, staged: true });
    // The stale ticket is released by the next hold, before the new alloc.
    expect(fixture.calls.some((call) => call === `release_bulk:${TICKET}`)).toBe(true);
    send(realm, { kind: "decode", generation: 1, id: 3, frame: 0, ...DECODE_IDENTITY });
    const facts = await waitReply(3, "facts");
    expect(facts.facts).toEqual(EXPECTED_FACTS);
    // The successful decode published the frame and its facts on the port.
    expect(made.calls).toHaveLength(2);
  });
});

describe("the decode worker's refusals", () => {
  it("refuses unknown fields with the F-230 vocabulary and calls no export", async () => {
    const fixture = makeGlue();
    const realm = await boot(fixture.glue);
    send(realm, { ...stageMessage({ id: 1 }), bogus: true });
    expect(await waitRefusal("UnknownOption", 1)).toMatchObject({ id: 1 });
    send(realm, { kind: "decode", generation: 1, id: 2, frame: 0, ...DECODE_IDENTITY, extra: 1 });
    expect(await waitRefusal("UnknownOption", 2)).toMatchObject({ id: 2 });
    send(realm, { kind: "facts", id: 3, frame: 0, extra: null });
    expect(await waitRefusal("UnknownOption", 3)).toMatchObject({ id: 3 });
    // Not one instance export ran, and the lazy instance never loaded.
    expect(fixture.calls).toEqual([]);
    expect(fixture.inits()).toBe(0);
  });

  it("refuses the multipart boundary on a decode, which only stage may carry", async () => {
    const fixture = makeGlue();
    const { realm } = await bootStaged(fixture);
    send(realm, {
      kind: "decode", generation: 1,
      id: 2,
      frame: 0,
      ...DECODE_IDENTITY,
      boundary: IDENTITY.boundary,
    });
    expect(await waitRefusal("UnknownOption")).toMatchObject({ id: 2 });
    // The refusal is the unknown-field check, reached before the instance
    // is touched and before any frame validation.
    expect(fixture.calls.some((call) => call.startsWith("decode_staged"))).toBe(false);
  });

  it("refuses malformed messages and value ranges with the same vocabulary", async () => {
    const fixture = makeGlue();
    const realm = await boot(fixture.glue);
    send(realm, null);
    expect(await waitRefusal("InvalidOptions")).toMatchObject({ ok: false });
    send(realm, { kind: "nonsense", id: 1 });
    expect(await waitRefusal("InvalidOptions", 1)).toMatchObject({ id: 1 });
    send(realm, { kind: "decode", generation: 1, id: 2, frame: 4294967296, ...DECODE_IDENTITY });
    expect(await waitRefusal("InvalidValue", 2)).toMatchObject({ id: 2 });
    send(realm, { kind: "decode", generation: 1, id: 3, frame: 0, study: 4, series: IDENTITY.series, instance: IDENTITY.instance });
    expect(await waitRefusal("InvalidValue", 3)).toMatchObject({ id: 3 });
    expect(fixture.calls).toEqual([]);
  });

  it("refuses a decode before any staging with the native wrong-uid answer and no lazy load", async () => {
    const fixture = makeGlue();
    const realm = await boot(fixture.glue);
    send(realm, { kind: "decode", generation: 0, id: 1, frame: 0, ...DECODE_IDENTITY });
    expect(await waitRefusal("wrong-uid", 1)).toMatchObject({ id: 1 });
    send(realm, { kind: "facts", id: 2, frame: 0 });
    expect(await waitRefusal("wrong-uid", 2)).toMatchObject({ id: 2 });
    // One lazy wasm instance on first stage, never earlier.
    expect(fixture.inits()).toBe(0);
    expect(fixture.calls).toEqual([]);
    // The worker is still usable: a stage after the refusals works.
    send(realm, stageMessage({ id: 3 }));
    expect(await waitReply(3, "status")).toMatchObject({ ok: true });
    expect(fixture.inits()).toBe(1);
  });

  it("refuses a decode with no bound port because the samples can only travel on the port", async () => {
    const fixture = makeGlue();
    const realm = await boot(fixture.glue);
    send(realm, stageMessage({ id: 1 }));
    expect(await waitReply(1, "status")).toMatchObject({ ok: true });
    send(realm, { kind: "decode", generation: 1, id: 2, frame: 0, ...DECODE_IDENTITY });
    expect(await waitRefusal("ExportUnavailable")).toMatchObject({ id: 2 });
  });

  it("refuses a malformed facts record with attribute and publishes nothing", async () => {
    const broken: Record<string, number>[] = [
      { kind: 7 },
      { kind: 1, sampleLen: SAMPLE_LEN },
      { columns: 0 },
      { rows: 0 },
      { frames: 0 },
      { sampleLen: 20 },
      { windowCenter: NaN },
      { windowFn: 5 },
      { invert: 2 },
      // window_source 2 is admitted since AC36, and 3 and 5 since F-300,
      // so the refused sources are 4, F-303's percentile window, and 6,
      // the first code past the vocabulary.
      { windowSource: 4 },
      { windowSource: 6 },
      // F-300. A VOI LUT record carries no window.
      { windowSource: 5, windowCenter: 40, windowWidth: 0 },
      { windowSource: 5, windowCenter: 0, windowWidth: 400 },
      { icc: 3 },
      { icc: 2, iccKind: 0 },
      { icc: 0, iccKind: 9 },
      { parseCount: 0 },
      // F-247. The reserved u32 is the presentation notice code now, and
      // only the closed vocabulary's codes parse. One past the last token
      // is refused.
      { reserved: 10 },
    ];
    for (const overrides of broken) {
      const fixture = makeGlue({ factsRecord: factsRecordBytes(overrides) });
      const { realm, portCalls } = await bootStaged(fixture);
      // Drop the boot's own replies, so every assertion below reads this
      // iteration's messages only.
      selfPosts = [];
      send(realm, { kind: "decode", generation: 1, id: 2, frame: 0, ...DECODE_IDENTITY });
      expect(await waitRefusal("attribute")).toMatchObject({ id: 2 });
      expect(portCalls).toHaveLength(0);
      expect(selfPosts.some((entry) => entry.message.kind === "facts")).toBe(false);
      // An ordinary refusal leaves the worker usable and the body staged.
      send(realm, { kind: "status", id: 3 });
      expect(await waitReply(3, "status")).toMatchObject({ ok: true, staged: true });
    }
  });
});

describe("the decode worker's port and lifecycle", () => {
  it("binds one port per spawn, on first stage or a port-only bootstrap, and reuses it on replacement", async () => {
    const fixture = makeGlue();
    const made = makePort();
    const realm = await boot(fixture.glue);
    // Port-only bootstrap: the port binds before any staging and no
    // instance loads, because one lazy wasm instance waits for first stage.
    send(realm, { kind: "stage", id: 1, port: made.port });
    expect(await waitReply(1, "status")).toMatchObject({ ok: true, staged: false });
    expect(fixture.inits()).toBe(0);
    send(realm, stageMessage({ id: 2 }));
    expect(await waitReply(2, "status")).toMatchObject({ ok: true });
    send(realm, { kind: "decode", generation: 1, id: 3, frame: 0, ...DECODE_IDENTITY });
    await waitReply(3, "facts");
    expect(made.calls.length).toBe(2);
    // A second port is refused, and the bound one keeps working.
    const second = makePort();
    send(realm, stageMessage({ id: 4, port: second.port }));
    expect(await waitRefusal("InvalidOptions")).toMatchObject({ id: 4 });
    send(realm, stageMessage({ id: 5 }));
    expect(await waitReply(5, "status")).toMatchObject({ ok: true });
    send(realm, { kind: "decode", generation: 2, id: 6, frame: 0, ...DECODE_IDENTITY });
    await waitReply(6, "facts");
    expect(second.calls).toHaveLength(0);
    expect(made.calls.length).toBe(4);
  });

  it("keeps the source and facts after reconstruction workspace contention", async () => {
    const fixture = makeGlue();
    const decode = fixture.glue.decode_staged as (frame: number) => number;
    let busy = false;
    fixture.glue.decode_staged = (frame: number) => {
      if (busy) {
        fixture.calls.push(`decode_staged:${frame}`);
        throw "reconstruction-busy";
      }
      return decode(frame);
    };
    const { realm, portCalls } = await bootStaged(fixture);
    const request = { kind: "decode", generation: 1, frame: 0, ...DECODE_IDENTITY };
    send(realm, { ...request, id: 2 });
    const applied = await waitReply(2, "facts");
    const publications = portCalls.length;
    const calls = fixture.calls.length;

    busy = true;
    send(realm, { ...request, id: 3 });
    expect(await waitRefusal("reconstruction-busy", 3)).toEqual({
      kind: "status", id: 3, ok: false, code: "reconstruction-busy",
    });
    expect(fixture.calls.slice(calls)).toEqual(["decode_staged:0"]);
    expect(portCalls).toHaveLength(publications);

    send(realm, { kind: "facts", id: 4, frame: 0 });
    expect(await waitReply(4, "facts")).toEqual({ ...applied, id: 4 });
    send(realm, { kind: "status", id: 5 });
    expect(await waitReply(5, "status")).toMatchObject({ staged: true, poisoned: false, generation: 1 });

    busy = false;
    send(realm, { ...request, id: 6 });
    expect(await waitReply(6, "facts")).toEqual({ ...applied, id: 6 });
    expect(portCalls).toHaveLength(publications + 2);
  });

  it("answers a status request with plain bounded state", async () => {
    const fixture = makeGlue();
    const { realm } = await bootStaged(fixture);
    send(realm, { kind: "status", id: 9 });
    expect(await waitReply(9, "status")).toEqual({
      kind: "status",
      id: 9,
      ok: true,
      staged: true,
      poisoned: false,
      generation: 1,
      frames: FRAMES,
      presets: [],
      sourceKind: 0,
    });
  });
});

describe("the decode worker's trap path", () => {
  it("reports a wasm trap from the cached panic record and poisons the instance permanently", async () => {
    const fixture = makeGlue({
      decodeStaged: () => {
        fixture.calls.push("decode_staged:0");
        throw new WebAssembly.RuntimeError("unreachable");
      },
      panicRecord: panicRecordBytes(1, "panicked at probe.rs:7:5"),
    });
    const { realm, portCalls } = await bootStaged(fixture);
    const callsAfterStage = fixture.calls.length;
    send(realm, { kind: "decode", generation: 1, id: 2, frame: 0, ...DECODE_IDENTITY });
    expect(await waitTrap(1)).toEqual({ kind: "trap", code: 1 });
    // The trapping export is the LAST export call. No sample_ptr, no
    // facts_ptr, no release_body and no release_bulk ran after the trap.
    expect(fixture.calls.length).toBe(callsAfterStage + 1);
    expect(fixture.calls[fixture.calls.length - 1]).toBe("decode_staged:0");
    expect(portCalls).toHaveLength(0);
    // Every later message answers the same plain trap code, still with no
    // export call, because recovery is owner respawn.
    send(realm, stageMessage({ id: 3 }));
    expect(await waitTrap(2)).toEqual({ kind: "trap", code: 1 });
    send(realm, { kind: "status", id: 4 });
    expect(await waitTrap(3)).toEqual({ kind: "trap", code: 1 });
    expect(fixture.calls.length).toBe(callsAfterStage + 1);
  });

  it("reports the fallback code when the trapped instance left no readable record", async () => {
    const fixture = makeGlue({
      stageBody: () => {
        fixture.calls.push(`stage_body:${TICKET}:${BODY_BYTES}`);
        throw new WebAssembly.RuntimeError("unreachable");
      },
      // No panic record was written: the magic reads zero, so the record
      // is absent and the fallback code names the dead instance anyway.
    });
    const realm = await boot(fixture.glue);
    send(realm, stageMessage({ id: 1 }));
    expect(await waitTrap(1)).toEqual({ kind: "trap", code: 1 });
    expect(fixture.calls[fixture.calls.length - 1]).toBe(`stage_body:${TICKET}:${BODY_BYTES}`);
  });

  it("traps at the arming point after stage_body succeeds on a probe build", async () => {
    const fixture = makeGlue({
      withProbeTrigger: true,
      probeTraps: true,
      panicRecord: panicRecordBytes(1, "panicked at probe.rs:7:5"),
    });
    const { realm, portCalls } = await bootStaged(fixture);
    send(realm, { kind: "decode", generation: 1, id: 2, frame: 0, ...DECODE_IDENTITY });
    await waitReply(2, "facts");
    const callsBeforeArm = fixture.calls.length;
    // A replacement stage runs the armed trigger after its stage_body, on
    // the instance that now holds the new body. The reply names the
    // location the worker read out of the record, evidence only a parsed
    // record carries, so a reply from a worker that never read the record
    // cannot pass.
    send(realm, stageMessage({ id: 3 }));
    expect(await waitTrap(1)).toEqual({ kind: "trap", code: 1, recorded: "probe.rs:7:5" });
    expect(fixture.calls.slice(callsBeforeArm)).toEqual([
      "release_body",
      `alloc:${BODY_BYTES}`,
      "bulk_ticket",
      `stage_body:${TICKET}:${BODY_BYTES}`,
      "stage_kind",
      "stage_presets_json",
      "panic_probe_trigger",
    ]);
    expect(portCalls).toHaveLength(2);
  });

  it("never calls a probe trigger the production build does not export", async () => {
    const fixture = makeGlue();
    const { realm } = await bootStaged(fixture);
    send(realm, stageMessage({ id: 2 }));
    expect(await waitReply(2, "status")).toMatchObject({ ok: true });
    expect(fixture.calls.some((call) => call === "panic_probe_trigger")).toBe(false);
  });

  it("skips the arming point when the page's consumed flag disarms the stage", async () => {
    // The page's one-shot arming flag is consumed by the first stage, so
    // every later stage of the respawned pair states testTrap false. The
    // served module still exports the probe, and the disarmed stage calls
    // none of it, which is what lets the recovery display show.
    const fixture = makeGlue({ withProbeTrigger: true, probeTraps: true });
    const { realm } = await bootStaged(fixture);
    const callsAfterBoot = fixture.calls.length;
    send(realm, stageMessage({ id: 2, testTrap: false }));
    expect(await waitReply(2, "status")).toMatchObject({ ok: true });
    expect(fixture.calls.slice(callsAfterBoot).some((call) => call === "panic_probe_trigger")).toBe(false);
    // An armed stage on the same probe build still traps after stage_body.
    send(realm, stageMessage({ id: 3, testTrap: true }));
    expect(await waitTrap(1)).toEqual({ kind: "trap", code: 1 });
  });

  it("refuses a stage testTrap that is not a boolean", async () => {
    const fixture = makeGlue({ withProbeTrigger: true });
    const realm = await boot(fixture.glue);
    send(realm, stageMessage({ id: 1, testTrap: "yes" }));
    expect(await waitRefusal("InvalidValue", 1)).toMatchObject({ id: 1 });
    expect(fixture.calls).toEqual([]);
  });
});

describe("the decode worker's release bridge", () => {
  it("confirms an owned release once, retires the source, and answers a duplicate as a clean no-op", async () => {
    const fixture = makeGlue();
    const { realm } = await bootStaged(fixture);
    send(realm, { kind: "decode", generation: 1, id: 2, frame: 0, ...DECODE_IDENTITY });
    await waitReply(2, "facts");
    send(realm, releaseMessage({ id: 3 }));
    // The confirmed release is the successful status shape plus released,
    // with staged false and the retained generation, and no frames field.
    expect(await waitReply(3, "status")).toEqual({
      kind: "status",
      id: 3,
      ok: true,
      released: true,
      staged: false,
      poisoned: false,
      generation: 1,
    });
    // Exactly one native release call confirmed the drop.
    expect(fixture.calls.filter((call) => call === "release_body")).toHaveLength(1);
    // After the confirmed release, decode and kept-facts requests use the
    // existing no-stage refusal without invoking native decode.
    send(realm, { kind: "facts", id: 4, frame: 0 });
    expect(await waitRefusal("wrong-uid", 4)).toMatchObject({ id: 4 });
    send(realm, { kind: "decode", generation: 1, id: 5, frame: 0, ...DECODE_IDENTITY });
    expect(await waitRefusal("wrong-uid", 5)).toMatchObject({ id: 5 });
    // An already-clean duplicate is a true no-op: no second native call.
    send(realm, releaseMessage({ id: 6 }));
    expect(await waitReply(6, "status")).toEqual({
      kind: "status",
      id: 6,
      ok: true,
      released: false,
      staged: false,
      poisoned: false,
      generation: 1,
    });
    expect(fixture.calls.filter((call) => call === "release_body")).toHaveLength(1);
    // The same instance and bound port restage and decode normally, and the
    // next successful stage increments the retained generation.
    send(realm, stageMessage({ id: 7 }));
    expect(await waitReply(7, "status")).toMatchObject({ ok: true, staged: true, generation: 2 });
    expect(fixture.calls.filter((call) => call === "release_body")).toHaveLength(1);
    send(realm, { kind: "decode", generation: 2, id: 8, frame: 0, ...DECODE_IDENTITY });
    const facts = await waitReply(8, "facts");
    expect(facts.facts).toEqual(EXPECTED_FACTS);
    expect(facts.generation).toBe(2);
  });

  it("answers a never-owned release as a true no-op that initializes no instance", async () => {
    const fixture = makeGlue();
    const realm = await boot(fixture.glue);
    send(realm, releaseMessage({ id: 1, generation: 0 }));
    expect(await waitReply(1, "status")).toEqual({
      kind: "status",
      id: 1,
      ok: true,
      released: false,
      staged: false,
      poisoned: false,
      generation: 0,
    });
    // No lazy instance, not one export call.
    expect(fixture.inits()).toBe(0);
    expect(fixture.calls).toEqual([]);
  });

  it("refuses a stale release with InvalidValue and preserves the newer staged source and its cached facts", async () => {
    const fixture = makeGlue();
    const { realm } = await bootStaged(fixture);
    send(realm, stageMessage({ id: 2 }));
    expect(await waitReply(2, "status")).toMatchObject({ ok: true, generation: 2 });
    send(realm, { kind: "decode", generation: 2, id: 3, frame: 0, ...DECODE_IDENTITY });
    const decoded = await waitReply(3, "facts");
    expect(decoded.generation).toBe(2);
    const callsBeforeStale = fixture.calls.length;
    send(realm, releaseMessage({ id: 4, generation: 1 }));
    expect(await waitRefusal("InvalidValue", 4)).toMatchObject({ id: 4 });
    // The stale release ran no native call and mutated nothing.
    expect(fixture.calls.length).toBe(callsBeforeStale);
    expect(fixture.calls.slice(callsBeforeStale).some((call) => call === "release_body")).toBe(false);
    // The newer source keeps its active body, status and cached facts.
    send(realm, { kind: "status", id: 5 });
    expect(await waitReply(5, "status")).toMatchObject({
      ok: true,
      staged: true,
      generation: 2,
      frames: FRAMES,
    });
    send(realm, { kind: "facts", id: 6, frame: 0 });
    const cached = await waitReply(6, "facts");
    expect(fixture.calls.length).toBe(callsBeforeStale);
    expect(cached.facts).toBe(decoded.facts);
    expect(cached.generation).toBe(2);
  });

  it("releases a failed stage's allocated slot and the retry stages validly", async () => {
    let stageCalls = 0;
    const fixture = makeGlue({
      stageBody: (ticket: number, len: number) => {
        stageCalls += 1;
        if (stageCalls === 1) throw "wrong-uid";
        fixture.calls.push(`stage_body:${ticket}:${len}`);
        return FRAMES;
      },
    });
    const made = makePort();
    const realm = await boot(fixture.glue);
    send(realm, stageMessage({ id: 1 }));
    expect(await waitRefusal("wrong-uid", 1)).toMatchObject({ id: 1 });
    // The failed stage left an allocated native slot behind a staged false
    // state, so the worker still owns the source at generation 0.
    send(realm, { kind: "status", id: 2 });
    expect(await waitReply(2, "status")).toMatchObject({
      ok: true,
      staged: false,
      poisoned: false,
      generation: 0,
    });
    send(realm, releaseMessage({ id: 3, generation: 0 }));
    expect(await waitReply(3, "status")).toEqual({
      kind: "status",
      id: 3,
      ok: true,
      released: true,
      staged: false,
      poisoned: false,
      generation: 0,
    });
    expect(fixture.calls.filter((call) => call === "release_body")).toHaveLength(1);
    // The ticket was retired with the slot, so the retry hold is fresh and
    // no native bulk release runs against a stale ticket.
    expect(fixture.calls.some((call) => call.startsWith("release_bulk"))).toBe(false);
    // The retry is the stage that binds the section 24 port, so the
    // successful decode it enables can publish the handoff.
    send(realm, stageMessage({ id: 4, port: made.port }));
    expect(await waitReply(4, "status")).toMatchObject({ ok: true, staged: true, generation: 1 });
    send(realm, { kind: "decode", generation: 1, id: 5, frame: 0, ...DECODE_IDENTITY });
    const facts = await waitReply(5, "facts");
    expect(facts.facts).toEqual(EXPECTED_FACTS);
  });

  it("refuses an owned release on a 0 return, keeps the source, and a retry confirms", async () => {
    let releaseCalls = 0;
    const fixture = makeGlue({
      releaseBody: () => {
        releaseCalls += 1;
        return releaseCalls === 1 ? 0 : 1;
      },
    });
    const { realm } = await bootStaged(fixture);
    send(realm, { kind: "decode", generation: 1, id: 2, frame: 0, ...DECODE_IDENTITY });
    const decoded = await waitReply(2, "facts");
    send(realm, releaseMessage({ id: 3 }));
    expect(await waitRefusal("ExportUnavailable", 3)).toMatchObject({ id: 3 });
    expect(fixture.calls.filter((call) => call === "release_body")).toHaveLength(1);
    // The 0 return claims no drop: the JS ownership, facts and metadata are
    // unchanged and available for a later confirmed retry.
    send(realm, { kind: "status", id: 4 });
    expect(await waitReply(4, "status")).toMatchObject({
      ok: true,
      staged: true,
      poisoned: false,
      generation: 1,
      frames: FRAMES,
    });
    send(realm, { kind: "facts", id: 5, frame: 0 });
    const cached = await waitReply(5, "facts");
    expect(cached.facts).toBe(decoded.facts);
    expect(cached.generation).toBe(1);
    // The later release returns 1 and completes the retirement.
    send(realm, releaseMessage({ id: 6 }));
    expect(await waitReply(6, "status")).toMatchObject({
      ok: true,
      released: true,
      staged: false,
      generation: 1,
    });
    expect(fixture.calls.filter((call) => call === "release_body")).toHaveLength(2);
  });

  it("validates the release envelope strictly with no export call", async () => {
    const fixture = makeGlue();
    const realm = await boot(fixture.glue);
    send(realm, { kind: "release", id: 1, generation: 0, extra: true });
    expect(await waitRefusal("UnknownOption", 1)).toMatchObject({ id: 1 });
    send(realm, { kind: "release", id: 2 });
    expect(await waitRefusal("InvalidValue", 2)).toMatchObject({ id: 2 });
    send(realm, releaseMessage({ id: 3, generation: -1 }));
    expect(await waitRefusal("InvalidValue", 3)).toMatchObject({ id: 3 });
    send(realm, releaseMessage({ id: 4, generation: 4294967296 }));
    expect(await waitRefusal("InvalidValue", 4)).toMatchObject({ id: 4 });
    send(realm, releaseMessage({ id: 5, generation: 1.5 }));
    expect(await waitRefusal("InvalidValue", 5)).toMatchObject({ id: 5 });
    expect(fixture.calls).toEqual([]);
    expect(fixture.inits()).toBe(0);
  });

  it("echoes an arbitrary low release id after high stage and decode ids", async () => {
    const fixture = makeGlue();
    // The page allocates ids from its own namespace, so the release id is
    // an arbitrary correlation and a low current id after high stage ids
    // still correlates with its own reply.
    const { realm } = await bootStaged(fixture, 100);
    send(realm, { kind: "decode", generation: 1, id: 102, frame: 0, ...DECODE_IDENTITY });
    await waitReply(102, "facts");
    send(realm, releaseMessage({ id: 2, generation: 1 }));
    const reply = await waitReply(2, "status");
    expect(reply).toMatchObject({ ok: true, released: true, staged: false, generation: 1 });
  });

  it("answers a release after a trap with the plain trap and calls no export", async () => {
    const fixture = makeGlue({
      decodeStaged: () => {
        fixture.calls.push("decode_staged:0");
        throw new WebAssembly.RuntimeError("unreachable");
      },
      panicRecord: panicRecordBytes(1, "panicked at probe.rs:7:5"),
    });
    const { realm } = await bootStaged(fixture);
    send(realm, { kind: "decode", generation: 1, id: 2, frame: 0, ...DECODE_IDENTITY });
    expect(await waitTrap(1)).toEqual({ kind: "trap", code: 1 });
    const callsAfterTrap = fixture.calls.length;
    // The poisoned worker guard precedes dispatch, so the release never
    // reaches its handler and never calls release_body.
    send(realm, releaseMessage({ id: 3 }));
    expect(await waitTrap(2)).toEqual({ kind: "trap", code: 1 });
    expect(fixture.calls.length).toBe(callsAfterTrap);
    expect(fixture.calls.some((call) => call === "release_body")).toBe(false);
  });
});


describe("messages during worker library startup", () => {
  it("queues the first stage and status while the leaf import is pending", async () => {
    const fixture = makeGlue();
    await boot(fixture.glue, realm => {
      send(realm, { kind: "status", id: 400 });
      send(realm, stageMessage({ id: 402 }));
      expect(selfPosts).toHaveLength(0);
    });
    const before = await waitReply(400, "status");
    const staged = await waitReply(402, "status");
    expect(before.ok).toBe(true);
    expect(before.generation).toBe(0);
    expect(staged.ok).toBe(true);
    expect(staged.generation).toBe(1);
    expect(selfPosts.filter(entry => entry.message.id === 400 || entry.message.id === 402)
      .map(entry => entry.message.id)).toEqual([400, 402]);
  });
});

// Literal existing provider values in TEST golds, never a product JS table.
const PRESET_CATALOGUE = [
  { id: "soft_tissue", label: "Soft tissue", center: 40, width: 400, function: "linear" },
  { id: "lung", label: "Lung", center: -600, width: 1500, function: "linear" },
  { id: "bone", label: "Bone", center: 300, width: 1500, function: "linear" },
];

describe("bounded source-owned native preset catalogue", () => {
  it("reads native rows once at stage and carries plain metadata with its own generation", async () => {
    const fixture = makeGlue({ stagePresets: () => JSON.stringify(PRESET_CATALOGUE) });
    const { realm } = await bootStaged(fixture);
    const stage = await waitReply(1, "status");
    expect(stage).toMatchObject({ staged: true, generation: 1, presets: PRESET_CATALOGUE });
    expect(containsBuffer(stage)).toBe(false);
    send(realm, { kind: "decode", generation: 1, id: 2, frame: 0, ...DECODE_IDENTITY });
    expect((await waitReply(2, "facts")).facts).toEqual(EXPECTED_FACTS);
    expect(fixture.calls.filter(call => call === "stage_presets_json")).toHaveLength(1);
    send(realm, releaseMessage({ id: 3 }));
    await waitReply(3, "status");
    send(realm, { kind: "status", id: 4 });
    const after = await waitReply(4, "status");
    expect(after.staged).toBe(false);
    expect(after).not.toHaveProperty("presets");
  });

  it("replaces the prior source's rows with the new native empty catalogue", async () => {
    let catalogue: unknown = JSON.stringify(PRESET_CATALOGUE);
    const fixture = makeGlue({ stagePresets: () => catalogue });
    const { realm } = await bootStaged(fixture);
    catalogue = "[]";
    send(realm, stageMessage({ id: 2 }));
    expect(await waitReply(2, "status")).toMatchObject({ staged: true, generation: 2, presets: [] });
    expect(fixture.calls.filter(call => call === "stage_presets_json")).toHaveLength(2);
  });

  it("refuses malformed bounded schemas and releases newly staged ownership before any decode", async () => {
    const row = PRESET_CATALOGUE[0]!;
    const malformed: unknown[] = [
      undefined, 7, "[", "null", "{}", " ".repeat(1024) + "[]",
      JSON.stringify([row, row]), JSON.stringify([...PRESET_CATALOGUE, row]),
      JSON.stringify([{ ...row, id: "unknown" }]), JSON.stringify([{ ...row, label: "wrong" }]),
      JSON.stringify([{ ...row, function: "sigmoid" }]), JSON.stringify([{ ...row, width: 0 }]),
      JSON.stringify([{ ...row, center: "40" }]), JSON.stringify([{ ...row, center: 1e100 }]),
      JSON.stringify([{ ...row, width: 1e100 }]), JSON.stringify([{ ...row, extra: true }]),
      JSON.stringify([{ id: row.id, center: 40, width: 400, function: "linear" }]),
    ];
    for (const bad of malformed) {
      const fixture = makeGlue({ stagePresets: () => bad });
      const realm = await boot(fixture.glue);
      send(realm, stageMessage());
      await waitRefusal("InvalidValue", 1);
      expect(fixture.calls.filter(call => call === "release_body")).toHaveLength(1);
      expect(fixture.calls.some(call => call.startsWith("decode_staged"))).toBe(false);
      send(realm, { kind: "status", id: 2 });
      expect(await waitReply(2, "status")).toMatchObject({ staged: false, generation: 0 });
      expect(await waitReply(2, "status")).not.toHaveProperty("presets");
    }
  });

  it("retires a failed replacement catalogue, then retries successfully without reinitializing the worker", async () => {
    let raw = JSON.stringify(PRESET_CATALOGUE);
    const fixture = makeGlue({ stagePresets: () => raw });
    const { realm } = await bootStaged(fixture);
    raw = "{}";
    send(realm, stageMessage({ id: 2 }));
    await waitRefusal("InvalidValue", 2);
    send(realm, { kind: "status", id: 3 });
    expect(await waitReply(3, "status")).toMatchObject({ staged: false, generation: 1 });
    expect(await waitReply(3, "status")).not.toHaveProperty("presets");
    raw = "[]";
    send(realm, stageMessage({ id: 4 }));
    expect(await waitReply(4, "status")).toMatchObject({ staged: true, generation: 2, presets: [] });
    expect(fixture.inits()).toBe(1);
    expect(fixture.calls.filter(call => call === "release_body")).toHaveLength(2);
  });

  it("keeps only failed-stage ticket ownership when catalogue cleanup refuses, for confirmed release retry", async () => {
    let releases = 0;
    const fixture = makeGlue({ stagePresets: () => "{}", releaseBody: () => ++releases === 1 ? 0 : 1 });
    const realm = await boot(fixture.glue);
    send(realm, stageMessage());
    await waitRefusal("InvalidValue", 1);
    send(realm, { kind: "decode", generation: 0, id: 2, frame: 0, ...DECODE_IDENTITY });
    await waitRefusal("wrong-uid", 2);
    expect(fixture.calls.some(call => call.startsWith("decode_staged"))).toBe(false);
    send(realm, releaseMessage({ id: 3, generation: 0 }));
    expect(await waitReply(3, "status")).toMatchObject({ released: true, staged: false, generation: 0 });
    expect(releases).toBe(2);
    send(realm, releaseMessage({ id: 4, generation: 0 }));
    expect(await waitReply(4, "status")).toMatchObject({ released: false });
    expect(releases).toBe(2);
  });

  it("names a missing native catalogue export and cleans up its acquired source", async () => {
    const fixture = makeGlue();
    delete fixture.glue.stage_presets_json;
    const realm = await boot(fixture.glue);
    send(realm, stageMessage());
    await waitRefusal("ExportUnavailable", 1);
    expect(fixture.calls.filter(call => call === "release_body")).toHaveLength(1);
    send(realm, { kind: "status", id: 2 });
    expect(await waitReply(2, "status")).toMatchObject({ staged: false });
  });

  it("never cleans up through another native export after catalogue read traps", async () => {
    const fixture = makeGlue({ stagePresets: () => { throw new WebAssembly.RuntimeError("unreachable"); } });
    const realm = await boot(fixture.glue);
    send(realm, stageMessage());
    await waitTrap(1);
    expect(fixture.calls.at(-1)).toBe("stage_presets_json");
    expect(fixture.calls).not.toContain("release_body");
    const count = fixture.calls.length;
    send(realm, releaseMessage({ id: 2, generation: 0 }));
    await waitTrap(2);
    expect(fixture.calls).toHaveLength(count);
  });
});

describe("preset catalogue replacement refusal", () => {
  it("retires the catalogue without claiming replacement when the old native release is unconfirmed", async () => {
    let release = 0;
    const fixture = makeGlue({ stagePresets: () => JSON.stringify(PRESET_CATALOGUE), releaseBody: () => release });
    const { realm } = await bootStaged(fixture);
    send(realm, stageMessage({ id: 2 }));
    await waitRefusal("ExportUnavailable", 2);
    expect(fixture.calls.filter(call => call.startsWith("stage_body"))).toHaveLength(1);
    expect(fixture.calls.filter(call => call === "stage_presets_json")).toHaveLength(1);
    send(realm, { kind: "status", id: 3 });
    expect(await waitReply(3, "status")).toMatchObject({ staged: true, generation: 1, presets: [] });
    release = 1;
    send(realm, releaseMessage({ id: 4 }));
    expect(await waitReply(4, "status")).toMatchObject({ released: true, staged: false });
  });
});


describe("fixed aspect companion transport", () => {
  it("publishes native32 scalars with paired and kept facts without changing facts", async () => {
    const fixture = makeGlue();
    const { realm, portCalls } = await bootStaged(fixture);
    send(realm, { kind: "decode", generation: 1, id: 20, frame: 0, ...DECODE_IDENTITY });
    const decoded = await waitReply(20, "facts");
    expect(decoded.aspect).toEqual(ASPECT);
    expect(decoded.facts).toEqual(EXPECTED_FACTS);
    expect(portCalls.at(-1)?.message.aspect).toEqual(ASPECT);
    expect(portCalls.at(-1)?.transfer).toEqual([]);
    send(realm, { kind: "facts", id: 22, frame: 0 });
    expect((await waitReply(22, "facts")).aspect).toEqual(ASPECT);
    expect(fixture.calls.filter(c => c.startsWith("display_aspect_staged"))).toEqual(["display_aspect_staged:0"]);
  });
  it("refuses a missing or invalid32 companion before transferring samples", async () => {
    for (const config of [{ aspectLength: 31 }, { aspectPointer: 0 }, { aspectRecord: new Uint8Array(32) }]) {
      const fixture = makeGlue(config);
      const { realm, portCalls } = await bootStaged(fixture);
      send(realm, { kind: "decode", generation: 1, id: 20, frame: 0, ...DECODE_IDENTITY });
      await waitRefusal("attribute", 20);
      expect(portCalls).toHaveLength(0);
    }
    const fixture = makeGlue(); delete fixture.glue.display_aspect_staged;
    const { realm, portCalls } = await bootStaged(fixture);
    send(realm, { kind: "decode", generation: 1, id: 20, frame: 0, ...DECODE_IDENTITY });
    await waitRefusal("ExportUnavailable", 20);
    expect(portCalls).toHaveLength(0);
  });
});


it("reacquires aspect memory after both native getter calls may replace its buffer", async () => {
  const fixture = makeGlue({ aspectRead: (_frame, memory) => {
    const replacement = new ArrayBuffer(memory.buffer.byteLength + 65536);
    new Uint8Array(replacement).set(new Uint8Array(memory.buffer));
    new DataView(replacement).setFloat64(ASPECT_PTR, 3, true);
    memory.buffer = replacement;
  } });
  const memory = fixture.glue.memory as { buffer: ArrayBuffer };
  fixture.glue.display_aspect_ptr = () => {
    const replacement = new ArrayBuffer(memory.buffer.byteLength + 65536);
    new Uint8Array(replacement).set(new Uint8Array(memory.buffer));
    new DataView(replacement).setFloat64(ASPECT_PTR, 4, true);
    memory.buffer = replacement;
    return ASPECT_PTR;
  };
  const { realm } = await bootStaged(fixture);
  send(realm, { kind: "decode", generation: 1, id: 20, frame: 0, ...DECODE_IDENTITY });
  expect((await waitReply(20, "facts")).aspect).toEqual({ ...ASPECT, rowStep: 4 });
});


it("rejects unknown wire codes, stale perframe identity and nonunit fallback metadata", async () => {
  const corruptions: Array<(view: DataView) => void> = [
    v => v.setFloat64(0, Number.NaN, true), v => v.setFloat64(8, -1, true),
    v => v.setUint32(16, 5, true), v => v.setUint32(20, 4, true),
    v => v.setUint32(24, 1, true), v => v.setUint32(28, 8, true),
    v => { v.setUint32(16, 4, true); },
    v => { v.setUint32(20, 1, true); },
  ];
  for (const corrupt of corruptions) {
    const bytes = Uint8Array.from([0,0,0,0,0,0,0,64,0,0,0,0,0,0,240,63,2,0,0,0,0,0,0,0,0,0,0,0,1,0,0,0]);
    corrupt(new DataView(bytes.buffer));
    const fixture = makeGlue({ aspectRecord: bytes });
    const { realm, portCalls } = await bootStaged(fixture);
    send(realm, { kind: "decode", generation: 1, id: 20, frame: 0, ...DECODE_IDENTITY });
    await waitRefusal("attribute", 20);
    expect(portCalls).toHaveLength(0);
    send(realm, { kind: "facts", id: 22, frame: 0 });
    await waitRefusal("frame", 22);
  }
});

const WAVEFORM_STAGE_CODES = ["waveform-record", "waveform-class", "waveform-groups", "waveform-interpretation", "waveform-channels", "waveform-count", "waveform-too-large", "waveform-truncated", "waveform-extra", "waveform-frequency", "waveform-skew", "waveform-bits-stored", "waveform-sign-bits", "waveform-calibration", "waveform-vr"];
const waveformOwners = new WeakMap<Record<string, unknown>, Record<string, unknown>>();
function waveformGlue(config: GlueConfig = {}) {
  const fixture = makeGlue({ frames: 1, stageKind: () => 1, ...config });
  const memory = { buffer: new ArrayBuffer(MEMORY_BYTES) };
  const bytes = config.waveformBytes ?? Uint8Array.from([87,70,77,49,4,0,0,0,32,32,32,32]);
  new Uint8Array(memory.buffer, 24576, bytes.length).set(bytes);
  const calls: string[] = [];
  const module = {
    default: () => ({ memory }),
    install_panic_hook: () => {},
    waveform_start: () => { calls.push("waveform_start"); return true; },
    waveform_feed: (kind: number, tag: number, fragment: Uint8Array) => {
      calls.push("waveform_feed");
      expect([kind, tag, ...fragment]).toEqual([0, 1, 12, 34]);
      return true;
    },
    waveform_finish: (parseCount: number, bigEndian: boolean) => {
      calls.push("waveform_finish"); expect(parseCount).toBe(1); expect(bigEndian).toBe(false);
      return config.waveformFinish?.() ?? bytes.length;
    },
    waveform_ptr: () => {
      calls.push("waveform_ptr");
      return config.waveformGetPointer?.() ?? config.waveformPointer ?? 24576;
    },
    release_waveform: () => { calls.push("release_waveform"); return 1; },
  };
  fixture.glue.waveform_project_staged = (study: string, series: string, instance: string,
      receive: (kind: number, tag: number, pointer: number, length: number) => boolean) => {
    expect({ study, series, instance }).toEqual(DECODE_IDENTITY);
    fixture.calls.push("waveform_project_staged");
    const source = fixture.glue.memory as { buffer: ArrayBuffer };
    new Uint8Array(source.buffer, SLOT_PTR, 2).set([12, 34]);
    expect(receive(0, 1, SLOT_PTR, 2)).toBe(true);
    return 2;
  };
  waveformOwners.set(fixture.glue, module);
  return { ...fixture, waveformCalls: calls, waveformMemory: memory, waveformModule: module };
}
function decodeMessage(id: number, generation = 1, overrides: Record<string, unknown> = {}) {
  return { kind: "decode", id, generation, frame: 0, ...DECODE_IDENTITY, ...overrides };
}

describe("native-owned waveform decoder source", () => {
  it("transfers one fresh bounded record only to the port and requalifies UIDs on later requests", async () => {
    const bytes = Uint8Array.from([87,70,77,49,4,0,0,0,32,32,32,32]);
    const fixture = waveformGlue({ waveformBytes: bytes });
    const { realm, portCalls } = await bootStaged(fixture);
    expect(await waitReply(1, "status")).toMatchObject({ sourceKind: 1, frames: 1, generation: 1, presets: [] });
    send(realm, decodeMessage(11)); await vi.waitFor(() => expect(portCalls).toHaveLength(1));
    const held = portCalls[0]!;
    expect(Object.keys(held.message).sort()).toEqual(["buffer", "decodeGeneration", "frame", "id", "kind"]);
    expect(held.message).toMatchObject({ kind: "waveform", id: 11, frame: 0, decodeGeneration: 1 });
    expect(held.transfer).toEqual([held.message.buffer]); expect(new Uint8Array(held.message.buffer as ArrayBuffer)).toEqual(bytes);
    new Uint8Array(fixture.waveformMemory.buffer, 24576, bytes.length).fill(99);
    expect(new Uint8Array(held.message.buffer as ArrayBuffer)).toEqual(bytes);
    send(realm, decodeMessage(13, 1, { instance: "2.25.999" })); await waitRefusal("wrong-uid", 13);
    send(realm, decodeMessage(15)); expect(await waitReply(15, "status")).toMatchObject({ ok: true, sourceKind: 1, generation: 1 });
    expect(portCalls).toHaveLength(1); expect(fixture.calls.filter(c => c === "waveform_project_staged")).toHaveLength(1);
    expect(fixture.waveformCalls.filter(c => c === "waveform_ptr")).toHaveLength(1);
    expect(fixture.calls.some(c => c.startsWith("decode_staged") || c === "facts_ptr" || c.startsWith("display_aspect"))).toBe(false);
    expect(selfPosts.every(entry => !containsBuffer(entry.message) && entry.transfer === undefined)).toBe(true);
  });

  it("rejects same-UID old generation before native export or new source transfer consumption", async () => {
    const fixture = waveformGlue(), { realm, portCalls } = await bootStaged(fixture);
    send(realm, stageMessage({ id: 2 })); await waitReply(2, "status");
    const before = fixture.calls.slice(); send(realm, decodeMessage(11, 1)); await waitRefusal("InvalidValue", 11);
    expect(fixture.calls).toEqual(before); expect(portCalls).toHaveLength(0);
    send(realm, decodeMessage(13, 2)); await vi.waitFor(() => expect(portCalls).toHaveLength(1));
    expect(portCalls[0]!.message.decodeGeneration).toBe(2);
  });

  it("does not consume transfer on a throwing post, and rejects nonzero waveform frames before UID export", async () => {
    const fixture = waveformGlue(), made = makePort(); let attempts = 0;
    const original = made.port as { postMessage: (message: unknown, transfer?: Transferable[]) => void };
    const port = { postMessage: (message: unknown, transfer?: Transferable[]) => { if (++attempts === 1) throw new Error("synthetic post refusal"); original.postMessage(message, transfer); } };
    const realm = await boot(fixture.glue); send(realm, stageMessage({ port })); await waitReply(1, "status");
    const before = fixture.calls.length; send(realm, decodeMessage(9, 1, { frame: 1 })); await waitRefusal("frame", 9); expect(fixture.calls).toHaveLength(before);
    send(realm, decodeMessage(11)); await waitRefusal("decode", 11); expect(made.calls).toHaveLength(0);
    send(realm, decodeMessage(13)); await vi.waitFor(() => expect(made.calls).toHaveLength(1));
    expect(fixture.waveformCalls.filter(c => c === "waveform_ptr")).toHaveLength(2);
  });

  it("cleans every exact known optional waveform-stage refusal and the parsed source without a stale ticket", async () => {
    for (const code of WAVEFORM_STAGE_CODES) {
      let first = true;
      const fixture = waveformGlue({ waveformFinish: () => { if (first) { first = false; throw code; } return 12; } });
      const realm = await boot(fixture.glue); send(realm, stageMessage()); await waitRefusal(code, 1);
      send(realm, releaseMessage({ id: 2, generation: 0 })); expect(await waitReply(2, "status")).toMatchObject({ released: false, staged: false });
      expect(fixture.calls.filter(c => c === "release_body")).toHaveLength(1);
      expect(fixture.waveformCalls.filter(c => c === "release_waveform")).toHaveLength(1);
      send(realm, stageMessage({ id: 3 })); expect(await waitReply(3, "status")).toMatchObject({ sourceKind: 1, generation: 1 });
      expect(fixture.calls.some(c => c.startsWith("release_bulk"))).toBe(false);
    }
  });

  it("rolls back a pending waveform when its optional module fails to load and admits a fresh retry", async () => {
    const fixture = waveformGlue();
    const retry = { ...fixture.waveformModule };
    fixture.waveformModule.default = () => { throw new Error("synthetic optional load failure"); };
    vi.doMock(WAVEFORM_GLUE_URL + "#1", () => retry);
    const realm = await boot(fixture.glue);
    send(realm, stageMessage()); await waitRefusal("CoreLoadFailed", 1);
    expect(fixture.calls).toContain("release_body");
    expect(fixture.calls).not.toContain("waveform_project_staged");
    expect(fixture.waveformCalls).toEqual([]);
    send(realm, { kind: "status", id: 2 });
    expect(await waitReply(2, "status")).toMatchObject({ staged: false, generation: 0, poisoned: false });
    send(realm, stageMessage({ id: 3 }));
    expect(await waitReply(3, "status")).toMatchObject({ staged: true, generation: 1, sourceKind: 1 });
    expect(fixture.waveformCalls).toEqual(["waveform_start", "waveform_feed", "waveform_finish"]);
    vi.doUnmock(WAVEFORM_GLUE_URL + "#1");
  });

  it("retries an unconfirmed optional release after the ordinary stage marker is retired", async () => {
    const fixture = waveformGlue();
    const { realm, portCalls } = await bootStaged(fixture);
    let releases = 0;
    fixture.waveformModule.release_waveform = () => ++releases === 1 ? 0 : 1;
    send(realm, releaseMessage({ id: 2 }));
    await waitRefusal("ExportUnavailable", 2);
    send(realm, decodeMessage(9));
    await waitRefusal("wrong-uid", 9);
    expect(portCalls).toEqual([]);
    send(realm, releaseMessage({ id: 3 }));
    expect(await waitReply(3, "status")).toMatchObject({ released: true, staged: false });
    send(realm, releaseMessage({ id: 4 }));
    expect(await waitReply(4, "status")).toMatchObject({ released: false });
    expect(releases).toBe(2);
    expect(fixture.calls.filter(c => c === "release_body")).toHaveLength(1);
    send(realm, stageMessage({ id: 5 }));
    expect(await waitReply(5, "status")).toMatchObject({ staged: true, generation: 2, sourceKind: 1 });
  });

  it("keeps a body-only waveform exclusive until its optional release is confirmed", async () => {
    const fixture = waveformGlue();
    const report = JSON.stringify({
      scope: CONFORMANCE_SCOPE, edition: "2026d",
      modules: { evaluated: false, sopClass: null, sopClassNote: null },
      counts: { elements: 4, notCheckedUn: 0 }, findings: [],
    });
    const reportBytes = new TextEncoder().encode(report);
    const memory = { buffer: new ArrayBuffer(MEMORY_BYTES) };
    new Uint8Array(memory.buffer, 24576, reportBytes.length).set(reportBytes);
    let checksLoaded = 0, releases = 0;
    const checks = {
      default: () => { checksLoaded++; return { memory }; }, install_panic_hook: () => {},
      checks_alloc: () => SLOT_PTR, checks_ticket: () => TICKET,
      checks_part10: () => reportBytes.length, checks_ptr: () => 24576,
      release_checks: () => 1,
    };
    const realm = await boot(fixture.glue, undefined, undefined, checks);
    send(realm, stageMessage());
    expect(await waitReply(1, "status")).toMatchObject({ staged: true, sourceKind: 1 });
    fixture.waveformModule.release_waveform = () => ++releases === 1 ? 0 : 1;
    send(realm, releaseMessage({ id: 2 }));
    await waitRefusal("ExportUnavailable", 2);
    send(realm, { kind: "checks-part10", id: 3, body: new ArrayBuffer(8) });
    await vi.waitFor(() => {
      expect(selfPosts.find(post => post.message.id === 3)?.message)
        .toEqual({ id: 3, kind: "status", ok: false, code: "staged" });
    });
    expect(checksLoaded).toBe(0);

    send(realm, releaseMessage({ id: 4 }));
    expect(await waitReply(4, "status")).toMatchObject({ released: true });
    send(realm, { kind: "checks-part10", id: 5, body: new ArrayBuffer(8) });
    expect(await waitReply(5, "checks-part10")).toEqual({ kind: "checks-part10", id: 5, report });
    expect(checksLoaded).toBe(1);
  });

  it("waits for committed optional retirement before allocating a replacement waveform", async () => {
    const fixture = waveformGlue();
    const { realm } = await bootStaged(fixture);
    let releases = 0;
    fixture.waveformModule.release_waveform = () => ++releases === 1 ? 0 : 1;
    const countAlloc = () => fixture.calls.filter(c => c.startsWith("alloc:")).length;
    const before = countAlloc();
    send(realm, stageMessage({ id: 2 }));
    await waitRefusal("ExportUnavailable", 2);
    expect(countAlloc()).toBe(before);
    send(realm, stageMessage({ id: 3 }));
    expect(await waitReply(3, "status")).toMatchObject({ staged: true, generation: 2, sourceKind: 1 });
    expect(countAlloc()).toBe(before + 1);
    expect(releases).toBe(2);
    expect(fixture.calls.filter(c => c === "release_body")).toHaveLength(1);
  });

  it("preserves nativeOwned after provisional waveform readiness cleanup returns0, then confirms release1", async () => {
    let releases = 0;
    const fixture = waveformGlue({ stagePresets: () => "{}", releaseBody: () => ++releases === 1 ? 0 : 1 });
    const realm = await boot(fixture.glue); send(realm, stageMessage()); await waitRefusal("InvalidValue", 1);
    send(realm, { kind: "status", id: 2 }); const status = await waitReply(2, "status");
    expect(status.staged).toBe(false); expect(status).not.toHaveProperty("sourceKind"); expect(status).not.toHaveProperty("frames");
    send(realm, releaseMessage({ id: 3, generation: 0 })); expect(await waitReply(3, "status")).toMatchObject({ released: true, staged: false }); expect(releases).toBe(2);
    send(realm, releaseMessage({ id: 4, generation: 0 })); expect(await waitReply(4, "status")).toMatchObject({ released: false }); expect(releases).toBe(2);
  });

  it("does not treat an unknown waveform prefix or getter-only code as a released stage slot", async () => {
    for (const code of ["waveform-unreviewed", "waveform-none"]) {
      const fixture = waveformGlue({ stageBody: () => { throw code; } }), realm = await boot(fixture.glue);
      send(realm, stageMessage()); await waitRefusal(code === "waveform-none" ? code : "decode", 1);
      send(realm, releaseMessage({ id: 2, generation: 0 })); expect(await waitReply(2, "status")).toMatchObject({ released: true });
      expect(fixture.calls.filter(c => c === "release_body")).toHaveLength(1);
    }
  });

  it("validates required generation schema before lazy loading", async () => {
    for (const generation of [undefined, -1, 4294967296, 1.5, "1", NaN]) {
      const fixture = waveformGlue(), realm = await boot(fixture.glue);
      send(realm, decodeMessage(1, 1, { generation })); await waitRefusal("InvalidValue", 1); expect(fixture.calls).toEqual([]); expect(fixture.inits()).toBe(0);
    }
  });

  it("keeps all source and port ownership at u32 generation exhaustion, while release still works", async () => {
    const fixture = makeGlue({ stagePresets: () => JSON.stringify(PRESET_CATALOGUE) });
    const realm = await boot(fixture.glue, undefined, 4294967294), made = makePort();
    send(realm, stageMessage({ port: made.port })); expect(await waitReply(1, "status")).toMatchObject({ generation: 4294967295, sourceKind: 0, presets: PRESET_CATALOGUE });
    const before = fixture.calls.slice(), other = makePort();
    send(realm, stageMessage({ id: 2, port: other.port })); await waitRefusal("InvalidValue", 2); expect(fixture.calls).toEqual(before);
    send(realm, { kind: "status", id: 3 }); expect(await waitReply(3, "status")).toMatchObject({ staged: true, generation: 4294967295, sourceKind: 0, presets: PRESET_CATALOGUE });
    send(realm, decodeMessage(11, 4294967295)); await waitReply(11, "facts"); expect(made.calls).toHaveLength(2); expect(other.calls).toHaveLength(0);
    send(realm, releaseMessage({ id: 4, generation: 4294967295 })); expect(await waitReply(4, "status")).toMatchObject({ released: true });
    const clean = fixture.calls.slice(); send(realm, stageMessage({ id: 5 })); await waitRefusal("InvalidValue", 5); expect(fixture.calls).toEqual(clean);
    send(realm, releaseMessage({ id: 6, generation: 4294967295 })); expect(await waitReply(6, "status")).toMatchObject({ released: false });
  });

  it("isolates a waveform getter stop and still releases the ordinary stage marker", async () => {
    const fixture = waveformGlue({ waveformGetPointer: () => { throw new WebAssembly.RuntimeError("synthetic unit failure"); } });
    const { realm } = await bootStaged(fixture); send(realm, decodeMessage(11)); await waitRefusal("CoreLoadFailed", 11);
    send(realm, releaseMessage({ id: 3 }));
    expect(await waitReply(3, "status")).toMatchObject({ released: true, staged: false, poisoned: false });
    expect(fixture.waveformCalls).not.toContain("release_waveform");
    expect(fixture.calls.filter(c => c === "release_body")).toHaveLength(1);
  });
});

describe("bounded waveform wire copying", () => {
  it("reads the optional owner's fresh memory after reading the record address", async () => {
    const expected = Uint8Array.from([87,70,77,49,4,0,0,0,32,32,32,32]);
    const fixture = waveformGlue({ waveformGetPointer: () => {
      const replacement = new ArrayBuffer(MEMORY_BYTES * 2);
      new Uint8Array(replacement, 24576, expected.length).set(expected);
      fixture.waveformMemory.buffer = replacement;
      return 24576;
    } });
    const { realm, portCalls } = await bootStaged(fixture); send(realm, decodeMessage(11));
    await vi.waitFor(() => expect(portCalls).toHaveLength(1)); expect(new Uint8Array(portCalls[0]!.message.buffer as ArrayBuffer)).toEqual(expected);
  });

  it("refuses every invalid length before stage publication and accepts a normal same-source retry", async () => {
    for (const length of [0, -1, NaN, 67108865]) {
      let size = length;
      const fixture = waveformGlue({ waveformFinish: () => size });
      const realm = await boot(fixture.glue);
      send(realm, stageMessage()); await waitRefusal("waveform-record", 1);
      expect(fixture.waveformCalls).not.toContain("waveform_ptr");
      size = 12;
      send(realm, stageMessage({ id: 2 }));
      expect(await waitReply(2, "status")).toMatchObject({ generation: 1, sourceKind: 1 });
    }
  });

  it("rejects invalid optional record addresses without consuming the transfer and allows a retry", async () => {
    for (const pointer of [0, 4294967296, MEMORY_BYTES - 4]) {
      let address = pointer;
      const fixture = waveformGlue({ waveformGetPointer: () => address });
      const { realm, portCalls } = await bootStaged(fixture);
      send(realm, decodeMessage(11)); await waitRefusal("waveform-record", 11);
      expect(portCalls).toHaveLength(0);
      address = 24576;
      send(realm, decodeMessage(13)); await vi.waitFor(() => expect(portCalls).toHaveLength(1));
    }
  });

  it("refuses missing or malformed native kind readiness and retains acquisition for a confirmed replacement retry", async () => {
    let kind: unknown = 2, releases = 0;
    const fixture = waveformGlue({ stageKind: () => kind, releaseBody: () => ++releases === 1 ? 0 : 1 });
    const realm = await boot(fixture.glue); send(realm, stageMessage()); await waitRefusal("InvalidValue", 1);
    kind = 1; send(realm, stageMessage({ id: 2 })); expect(await waitReply(2, "status")).toMatchObject({ ok: true, sourceKind: 1, generation: 1 });
    expect(releases).toBe(2); expect(fixture.calls.some(c => c.startsWith("release_bulk"))).toBe(false);
    const missing = waveformGlue(); delete missing.glue.stage_kind;
    const other = await boot(missing.glue); send(other, stageMessage()); await waitRefusal("ExportUnavailable", 1);
    expect(missing.calls.filter(c => c === "release_body")).toHaveLength(1);
  });
});

describe("confirmed provisional versus failed-slot replacement", () => {
  it("retains provisional waveform ticket0 through replacement release0 and retries only after release1", async () => {
    let releases = 0, catalogue = "{}";
    const fixture = waveformGlue({ stagePresets: () => catalogue, releaseBody: () => ++releases < 3 ? 0 : 1 });
    const realm = await boot(fixture.glue); send(realm, stageMessage()); await waitRefusal("InvalidValue", 1);
    catalogue = "[]"; const before = fixture.calls.filter(c => c.startsWith("alloc:")).length;
    send(realm, stageMessage({ id: 2 })); await waitRefusal("ExportUnavailable", 2);
    expect(fixture.calls.filter(c => c.startsWith("alloc:"))).toHaveLength(before);
    send(realm, { kind: "status", id: 3 }); expect(await waitReply(3, "status")).toMatchObject({ staged: false, generation: 0 });
    send(realm, stageMessage({ id: 4 })); expect(await waitReply(4, "status")).toMatchObject({ staged: true, generation: 1, sourceKind: 1 });
    expect(releases).toBe(3); expect(fixture.calls.some(c => c.startsWith("release_bulk"))).toBe(false);
  });

  it("preserves an ordinary failed-image ticket on release_bulk0 without allocating, then replaces after true", async () => {
    let stages = 0, released = 0;
    const fixture = makeGlue({ stageBody: () => { if (++stages === 1) throw "wrong-uid"; return FRAMES; }, releaseBulk: () => released });
    const realm = await boot(fixture.glue); send(realm, stageMessage()); await waitRefusal("wrong-uid", 1);
    const before = fixture.calls.slice(); send(realm, stageMessage({ id: 2 })); await waitRefusal("ExportUnavailable", 2);
    expect(fixture.calls.slice(before.length)).toEqual([`release_bulk:${TICKET}`]); expect(stages).toBe(1);
    released = 1; send(realm, stageMessage({ id: 3 })); expect(await waitReply(3, "status")).toMatchObject({ staged: true, sourceKind: 0, generation: 1 });
    expect(stages).toBe(2); expect(fixture.calls).not.toContain("release_body");
  });
});

describe("slot acquisition before bulk copy settlement", () => {
  it("retains the NEW ticket when old-slot release succeeds but copy and new-slot cleanup refuse", async () => {
    let allocations = 0, tickets = 6, stages = 0;
    const fixture = makeGlue({ alloc: () => ++allocations === 2 ? MEMORY_BYTES - 1 : SLOT_PTR,
      bulkTicket: () => ++tickets, releaseBulk: ticket => ticket === 8 ? 0 : 1,
      stageBody: () => { if (++stages === 1) throw "wrong-uid"; return FRAMES; } });
    const realm = await boot(fixture.glue); send(realm, stageMessage()); await waitRefusal("wrong-uid", 1);
    send(realm, stageMessage({ id: 2 })); await waitRefusal("ExportUnavailable", 2);
    expect(fixture.calls.filter(c => c.startsWith("release_bulk"))).toEqual(["release_bulk:7", "release_bulk:8"]);
    expect(stages).toBe(1);
    send(realm, releaseMessage({ id: 3, generation: 0 })); expect(await waitReply(3, "status")).toMatchObject({ released: true, staged: false });
    expect(fixture.calls.filter(c => c === "release_body")).toHaveLength(1);
    send(realm, stageMessage({ id: 4 })); expect(await waitReply(4, "status")).toMatchObject({ staged: true, generation: 1, sourceKind: 0 });
    expect(stages).toBe(2);
  });

  it("keeps provisional native ownership when alloc succeeds but ticket is0 or throws", async () => {
    for (const failure of ["zero", "throw"]) {
      let first = true;
      const fixture = makeGlue({ bulkTicket: () => {
        if (first) { first = false; if (failure === "throw") throw new Error("synthetic ticket refusal"); return 0; }
        return TICKET;
      } });
      const realm = await boot(fixture.glue); send(realm, stageMessage()); await waitRefusal(failure === "zero" ? "AllocationRefused" : "decode", 1);
      expect(fixture.calls.some(c => c.startsWith("stage_body"))).toBe(false);
      send(realm, releaseMessage({ id: 2, generation: 0 })); expect(await waitReply(2, "status")).toMatchObject({ released: true, staged: false });
      send(realm, stageMessage({ id: 3 })); expect(await waitReply(3, "status")).toMatchObject({ staged: true, sourceKind: 0, generation: 1 });
      expect(fixture.calls.filter(c => c === "release_body")).toHaveLength(1);
    }
  });
});

describe("ROOT independent failed new-slot acquisition", () => {
  it("keeps ownership when oldslot retires but the new copy and cleanup refuse", async () => {
    let allocations = 0, bulkReleases = 0, stages = 0;
    const fixture = makeGlue({stageBody: () => { if (++stages === 1) throw "wrong-uid"; return FRAMES; }});
    fixture.glue.alloc = (len: number) => { fixture.calls.push(`alloc:${len}`); return ++allocations === 2 ? MEMORY_BYTES - 1 : SLOT_PTR; };
    fixture.glue.bulk_ticket = () => TICKET + allocations - 1;
    fixture.glue.release_bulk = (ticket: number) => { fixture.calls.push(`release_bulk:${ticket}`); return ++bulkReleases === 1 ? 1 : 0; };
    const realm = await boot(fixture.glue);
    send(realm, stageMessage()); await waitRefusal("wrong-uid", 1);
    send(realm, stageMessage({id:2})); expect(await waitReply(2,"status")).toMatchObject({ok:false});
    expect(stages).toBe(1);
    send(realm, {kind:"release",id:3,generation:0});
    expect(await waitReply(3,"status")).toMatchObject({ok:true,released:true,staged:false});
    expect(fixture.calls).toContain("release_body");
    send(realm, stageMessage({id:4}));
    expect(await waitReply(4,"status")).toMatchObject({ok:true,staged:true,generation:1});
  });
});

/**
 * F-249's `metadata` message, transcribed from the plan's Approach step 6
 * and AC9, AC10 and AC18 before the handler was written: the envelope keys
 * `kind`, `requestToken`, `generation`, `study`, `series`, `instance`,
 * `parseCount` and `rows`, beside the worker's `id` and the
 * `decodeGeneration` of the lead amendment after the remote wasm slice,
 * which follows the waveform replies: `generation` is the page's remote
 * token echoed untouched, `decodeGeneration` the worker's per-stage
 * counter. The cases also pin the parse count read after the walk from the
 * live record at offset 68, the buffer freed by `release_metadata` after
 * the copy out, the refusal codes, and the trap-state answer that calls no
 * export.
 */
describe("the decode worker's metadata rows", () => {
  const METADATA_PTR = 32768;
  /** The page's remote token, deliberately unlike the worker's counter. */
  const PAGE_GENERATION = 41;
  const SENTINEL = "SENTINEL^F249";
  const ROWS = `[{"tag":"(0010,0010)","vr":"PN","name":"PatientName","value":"${SENTINEL}","vm":1,"depth":0,"creator":"","clipped":false,"bulk":false,"kind":"element"}]`;

  /** The native walk: it holds the rows and refreshes offset 68 from the
   * live counter, exactly what `remote.rs` does after its walk. */
  function withMetadata(
    fixture: GlueFixture,
    options: { walk?: () => number; pointer?: number; rows?: Uint8Array; parseCount?: number } = {},
  ): void {
    const backing = (fixture.glue.memory as { buffer: ArrayBuffer }).buffer;
    fixture.glue.metadata = (study: string, series: string, instance: string) => {
      fixture.calls.push("metadata");
      if (options.walk !== undefined) return options.walk();
      if (study !== IDENTITY.study || series !== IDENTITY.series || instance !== IDENTITY.instance) {
        throw "wrong-uid";
      }
      const bytes = options.rows ?? new TextEncoder().encode(ROWS);
      new Uint8Array(backing, METADATA_PTR, bytes.byteLength).set(bytes);
      new DataView(backing).setUint32(FACTS_PTR + 68, options.parseCount ?? 1, true);
      return bytes.byteLength;
    };
    fixture.glue.metadata_ptr = () => {
      fixture.calls.push("metadata_ptr");
      return options.pointer ?? METADATA_PTR;
    };
    fixture.glue.release_metadata = () => {
      fixture.calls.push("release_metadata");
      return 1;
    };
  }

  function metadataMessage(overrides: Record<string, unknown> = {}): Record<string, unknown> {
    return { kind: "metadata", id: 5, requestToken: 9, generation: PAGE_GENERATION, decodeGeneration: 1, ...DECODE_IDENTITY, ...overrides };
  }

  it("answers after stage alone with the envelope, the live parse count and a freed buffer", async () => {
    const fixture = makeGlue();
    withMetadata(fixture);
    const consoleCalls: unknown[] = [];
    const spies = (["log", "info", "warn", "error", "debug"] as const).map((name) =>
      vi.spyOn(console, name).mockImplementation((...args: unknown[]) => { consoleCalls.push(args); }));
    const { realm } = await bootStaged(fixture);
    const afterStage = fixture.calls.length;
    for (const id of [5, 6]) {
      send(realm, metadataMessage({ id, requestToken: id + 4 }));
      expect(await waitReply(id, "metadata")).toEqual({
        kind: "metadata",
        id,
        requestToken: id + 4,
        generation: PAGE_GENERATION,
        decodeGeneration: 1,
        ...DECODE_IDENTITY,
        parseCount: 1,
        rows: ROWS,
      });
    }
    // The walk, the copy out, the free, then the live record. No decode, no
    // second stage, and the rows travel as a string with no transfer list.
    const once = ["metadata", "metadata_ptr", "release_metadata", "facts_ptr"];
    expect(fixture.calls.slice(afterStage)).toEqual([...once, ...once]);
    const reply = selfPosts.find((entry) => entry.message.kind === "metadata");
    expect(reply?.transfer).toBeUndefined();
    expect(containsBuffer(reply?.message)).toBe(false);
    // AC18: the worker logs nothing, so no patient value reaches the console.
    expect(consoleCalls).toEqual([]);
    for (const spy of spies) spy.mockRestore();
  });

  it("refuses not-staged before any stage with no lazy load and no export", async () => {
    const fixture = makeGlue();
    withMetadata(fixture);
    const realm = await boot(fixture.glue);
    send(realm, metadataMessage({ decodeGeneration: 0 }));
    expect(await waitRefusal("not-staged", 5)).toEqual({ kind: "status", ok: false, code: "not-staged", id: 5 });
    expect(fixture.calls).toEqual([]);
    expect(fixture.inits()).toBe(0);
  });

  it("forwards the native wrong-uid before the walk, frees nothing it never held, and stays usable", async () => {
    const fixture = makeGlue();
    withMetadata(fixture);
    const { realm } = await bootStaged(fixture);
    const afterStage = fixture.calls.length;
    send(realm, metadataMessage({ instance: "2.25.9" }));
    expect(await waitRefusal("wrong-uid", 5)).toEqual({ kind: "status", ok: false, code: "wrong-uid", id: 5 });
    expect(fixture.calls.slice(afterStage)).toEqual(["metadata"]);
    send(realm, metadataMessage({ id: 6 }));
    expect(await waitReply(6, "metadata")).toMatchObject({ rows: ROWS, parseCount: 1 });
    send(realm, { kind: "decode", generation: 1, id: 7, frame: 0, ...DECODE_IDENTITY });
    expect((await waitReply(7, "facts")).facts).toEqual(EXPECTED_FACTS);
  });

  it("refuses a stale generation and malformed fields before any native call", async () => {
    const fixture = makeGlue();
    withMetadata(fixture);
    const { realm } = await bootStaged(fixture);
    const afterStage = fixture.calls.length;
    send(realm, metadataMessage({ decodeGeneration: 0 }));
    expect(await waitRefusal("InvalidValue", 5)).toMatchObject({ id: 5 });
    send(realm, metadataMessage({ id: 9, decodeGeneration: undefined }));
    expect(await waitRefusal("InvalidValue", 9)).toMatchObject({ id: 9 });
    send(realm, metadataMessage({ id: 6, requestToken: -1 }));
    expect(await waitRefusal("InvalidValue", 6)).toMatchObject({ id: 6 });
    send(realm, metadataMessage({ id: 7, study: 4 }));
    expect(await waitRefusal("InvalidValue", 7)).toMatchObject({ id: 7 });
    send(realm, { ...metadataMessage({ id: 8 }), frame: 0 });
    expect(await waitRefusal("UnknownOption", 8)).toMatchObject({ id: 8 });
    expect(fixture.calls.slice(afterStage)).toEqual([]);
  });

  it("frees the buffer when the copy out is refused, and refuses rows that are not UTF-8", async () => {
    const fixture = makeGlue();
    withMetadata(fixture, { pointer: MEMORY_BYTES });
    const { realm } = await bootStaged(fixture);
    const afterStage = fixture.calls.length;
    send(realm, metadataMessage());
    expect(await waitRefusal("attribute", 5)).toEqual({ kind: "status", ok: false, code: "attribute", id: 5 });
    expect(fixture.calls.slice(afterStage)).toEqual(["metadata", "metadata_ptr", "release_metadata"]);

    const invalidUtf8 = makeGlue();
    withMetadata(invalidUtf8, { rows: Uint8Array.from([0x5b, 0xff, 0x5d]) });
    const staged = await bootStaged(invalidUtf8);
    const before = invalidUtf8.calls.length;
    send(staged.realm, metadataMessage({ id: 6 }));
    expect(await waitRefusal("attribute", 6)).toMatchObject({ id: 6 });
    expect(invalidUtf8.calls.slice(before)).toEqual(["metadata", "metadata_ptr", "release_metadata"]);
  });

  it("reports a trap during the walk, frees nothing after it, and answers later requests with the trap alone", async () => {
    const fixture = makeGlue();
    withMetadata(fixture, { walk: () => { throw new WebAssembly.RuntimeError("unreachable"); } });
    const { realm } = await bootStaged(fixture);
    const afterStage = fixture.calls.length;
    send(realm, metadataMessage());
    expect(await waitTrap(1)).toMatchObject({ kind: "trap" });
    expect(fixture.calls.slice(afterStage)).toEqual(["metadata"]);
    send(realm, metadataMessage({ id: 6 }));
    expect(await waitTrap(2)).toMatchObject({ kind: "trap" });
    expect(fixture.calls.slice(afterStage)).toEqual(["metadata"]);
    expect(selfPosts.some((entry) => entry.message.kind === "metadata")).toBe(false);
    expect(JSON.stringify(selfPosts.map((entry) => entry.message))).not.toContain(SENTINEL);
  });

  it("echoes the page's remote generation untouched, whatever its value, and checks only decodeGeneration", async () => {
    const fixture = makeGlue();
    withMetadata(fixture);
    const { realm } = await bootStaged(fixture);
    for (const [id, token] of [[5, 0], [6, 7], [7, 2 ** 40]] as const) {
      send(realm, metadataMessage({ id, generation: token }));
      expect(await waitReply(id, "metadata")).toMatchObject({ generation: token, decodeGeneration: 1 });
    }
  });

  it("forwards the native not-image refusal of a staged waveform", async () => {
    const fixture = makeGlue();
    withMetadata(fixture, { walk: () => { throw "not-image"; } });
    const { realm } = await bootStaged(fixture);
    const afterStage = fixture.calls.length;
    send(realm, metadataMessage());
    expect(await waitRefusal("not-image", 5)).toEqual({ kind: "status", ok: false, code: "not-image", id: 5 });
    expect(fixture.calls.slice(afterStage)).toEqual(["metadata"]);
  });

  it("refuses a live record whose parse count is 0 as attribute, after freeing the rows", async () => {
    const fixture = makeGlue();
    withMetadata(fixture, { parseCount: 0 });
    const { realm } = await bootStaged(fixture);
    const afterStage = fixture.calls.length;
    send(realm, metadataMessage());
    expect(await waitRefusal("attribute", 5)).toEqual({ kind: "status", ok: false, code: "attribute", id: 5 });
    expect(fixture.calls.slice(afterStage)).toEqual(["metadata", "metadata_ptr", "release_metadata", "facts_ptr"]);
    expect(selfPosts.some((entry) => entry.message.kind === "metadata")).toBe(false);
  });
});

describe("the decode worker's conformance report", () => {
  const REPORT_PTR = 32768;
  const REPORT = JSON.stringify({
    scope: CONFORMANCE_SCOPE, edition: "2026d",
    modules: { evaluated: false, sopClass: null, sopClassNote: null },
    counts: { elements: 4, notCheckedUn: 0 },
    findings: [],
  });
  const BODY = new Uint8Array([1, 3, 7, 9]);

  const PACKET = new Uint8Array([31, 37, 41]);

  function mockReport(raw = REPORT, length?: number) {
    const buffer = new ArrayBuffer(65536);
    const bytes = new TextEncoder().encode(raw);
    new Uint8Array(buffer, REPORT_PTR, bytes.length).set(bytes);
    const calls: string[] = [];
    const glue = {
      default: () => ({ memory: { buffer } }),
      install_panic_hook: () => {},
      checks_alloc: (size: number) => {
        calls.push(`checks_alloc:${size}`);
        return SLOT_PTR;
      },
      checks_ticket: () => {
        calls.push("checks_ticket");
        return TICKET;
      },
      checks_part10: (ticket: number, len: number) => {
        calls.push("checks_part10");
        expect(ticket).toBe(TICKET);
        expect(len).toBe(BODY.length);
        expect(new Uint8Array(buffer, SLOT_PTR, len)).toEqual(BODY);
        return bytes.length;
      },
      checks_start: () => {
        calls.push("checks_start");
        return true;
      },
      checks_observe: (kind: number, packet: Uint8Array) => {
        calls.push("checks_observe");
        expect(kind).toEqual(0);
        expect(packet).toEqual(PACKET);
        return true;
      },
      checks_finish: () => {
        calls.push("checks_finish");
        return length ?? bytes.length;
      },
      checks_ptr: () => {
        calls.push("checks_ptr");
        return REPORT_PTR;
      },
      release_checks: () => {
        calls.push("release_checks");
        return 1;
      },
    };
    return { calls, glue };
  }

  function mockProjection(fixture: GlueFixture) {
    fixture.glue.checks_project_staged = (study: string, series: string, instance: string, receive: (kind: number, ptr: number, len: number) => boolean) => {
      fixture.calls.push("checks_project_staged");
      if (study !== IDENTITY.study || series !== IDENTITY.series || instance !== IDENTITY.instance) throw "wrong-uid";
      const memory = fixture.glue.memory as { buffer: ArrayBuffer };
      new Uint8Array(memory.buffer, SLOT_PTR, PACKET.length).set(PACKET);
      expect(receive(0, SLOT_PTR, PACKET.length)).toBe(true);
    };
  }

  it("consumes the local body in the lazy report module and never loads the decoder", async () => {
    const fixture = makeGlue();
    const reporter = mockReport();
    const realm = await boot(fixture.glue, undefined, undefined, reporter.glue);
    expect(reporter.calls).toEqual([]);
    for (const id of [10, 11]) {
      send(realm, { kind: "checks-part10", id, body: BODY.buffer });
      expect(await waitReply(id, "checks-part10")).toEqual({ kind: "checks-part10", id, report: REPORT });
    }
    const actions = [`checks_alloc:${BODY.length}`, "checks_ticket", "checks_part10", "checks_ptr", "release_checks"];
    expect(reporter.calls).toEqual([...actions, ...actions]);
    expect(fixture.inits()).toBe(0);
  });

  it("keeps a staged source intact across stale checks, refused identity, and a borrowed observation", async () => {
    const fixture = makeGlue();
    const reporter = mockReport();
    mockProjection(fixture);
    const { realm, portCalls } = await bootStaged(fixture, 1, reporter.glue);
    const initial = fixture.calls.length;
    const request = { kind: "checks-staged", decodeGeneration: 1, ...DECODE_IDENTITY };
    send(realm, { ...request, id: 9, decodeGeneration: 0 });
    await waitRefusal("InvalidValue", 9);
    send(realm, { kind: "checks-part10", id: 10, body: BODY.buffer });
    await waitRefusal("staged", 10);
    expect(fixture.calls.slice(initial)).toEqual([]);
    expect(reporter.calls).toEqual([]);
    send(realm, { ...request, id: 11, instance: "2.25.19" });
    await waitRefusal("wrong-uid", 11);
    send(realm, { ...request, id: 12 });
    expect(await waitReply(12, "checks-staged")).toEqual({ ...request, id: 12, report: REPORT });
    expect(fixture.calls.slice(initial)).toEqual(["checks_project_staged", "checks_project_staged"]);
    expect(reporter.calls).toEqual([
      "checks_start", "release_checks",
      "checks_start", "checks_observe", "checks_finish", "checks_ptr", "release_checks",
    ]);
    expect(portCalls).toEqual([]);
    send(realm, { kind: "release", id: 13, generation: 1 });
    await waitReply(13, "status");
    const released = fixture.calls.length;
    send(realm, { ...request, id: 14 });
    await waitRefusal("not-staged", 14);
    expect(fixture.calls.slice(released)).toEqual([]);
  });

  it("refuses over-budget and malformed native results and frees each held report", async () => {
    for (const [raw, length, code] of [
      [REPORT, 2 * 1024 * 1024 + 1, "report-budget"],
      ["{", 1, "attribute"],
    ] as const) {
      const fixture = makeGlue();
      const reporter = mockReport(raw, length);
      mockProjection(fixture);
      const { realm } = await bootStaged(fixture, 1, reporter.glue);
      send(realm, { kind: "checks-staged", id: 9, decodeGeneration: 1, ...DECODE_IDENTITY });
      await waitRefusal(code, 9);
      expect(reporter.calls.slice(-2)).toEqual(length === 1 ? ["checks_ptr", "release_checks"] : ["checks_finish", "release_checks"]);
    }
  });

  it("forwards the report budget refusal only from a Checks request", async () => {
    const fixture = makeGlue({ decodeStaged: () => { throw "report-budget"; } });
    const reporter = mockReport();
    mockProjection(fixture);
    reporter.glue.checks_finish = () => { throw "report-budget"; };
    const { realm, portCalls } = await bootStaged(fixture, 1, reporter.glue);
    send(realm, { kind: "decode", id: 9, generation: 1, frame: 0, ...DECODE_IDENTITY });
    await waitRefusal("decode", 9);
    send(realm, { kind: "checks-staged", id: 10, decodeGeneration: 1, ...DECODE_IDENTITY });
    await waitRefusal("report-budget", 10);
    expect(portCalls).toEqual([]);
  });

  it("retries a stopped optional Checks module without retiring the staged decoder", async () => {
    const fixture = makeGlue();
    mockProjection(fixture);
    const stopped = mockReport();
    stopped.glue.checks_observe = () => { throw new WebAssembly.RuntimeError("optional checker stopped"); };
    const retry = mockReport();
    vi.doMock(CHECKS_GLUE_URL + "#1", () => retry.glue);
    const { realm } = await bootStaged(fixture, 1, stopped.glue);
    const request = { kind: "checks-staged", decodeGeneration: 1, ...DECODE_IDENTITY };
    send(realm, { ...request, id: 9 });
    await waitRefusal("CoreLoadFailed", 9);
    expect(stopped.calls).toEqual(["checks_start"]);
    send(realm, { ...request, id: 10 });
    expect(await waitReply(10, "checks-staged")).toEqual({ ...request, id: 10, report: REPORT });
    expect(retry.calls).toEqual(["checks_start", "checks_observe", "checks_finish", "checks_ptr", "release_checks"]);
    expect(fixture.inits()).toBe(1);
    expect(fixture.calls).not.toContain("release_body");
    vi.doUnmock(CHECKS_GLUE_URL + "#1");
  });

  it("refuses invalid request fields and a released stage without loading the decoder", async () => {
    const fixture = makeGlue();
    const realm = await boot(fixture.glue);
    send(realm, { kind: "checks-part10", id: 1, body: BODY });
    await waitRefusal("InvalidValue", 1);
    send(realm, { kind: "checks-part10", id: 2, body: BODY.buffer, study: "2.25.4" });
    await waitRefusal("UnknownOption", 2);
    send(realm, { kind: "checks-staged", id: 3, decodeGeneration: 0, ...DECODE_IDENTITY });
    await waitRefusal("not-staged", 3);
    expect(fixture.inits()).toBe(0);
  });
});
