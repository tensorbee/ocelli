/**
 * The render worker's protocol contract, exercised in a mocked worker realm.
 *
 * F-202 Scope item 2. The actual worker module is imported for its side
 * effects: it binds `self.onmessage` in this stubbed realm, exactly as a real
 * worker realm binds it. The eight leaf library URLs the worker imports are
 * aliased to the real `@ocelli/core` sources through `vi.importActual`, so
 * `writeStack`, `acceptTransferredFrame`, `writeCommands`, `packCommands`,
 * `sessionBulkSink`, `sessionCommandSink`, `frameResident`, `showResident`,
 * `releaseSeries`, `setFrameBudget`, `readPanicRecord`, `loadCore` and
 * `refuseUnknownOptions` are the landed implementations, not test doubles.
 * The render glue is a namespace this test owns, shaped like the wasm-pack
 * web glue: a default initialiser returning the instance exports and the
 * named wrapper exports beside it. The mocked native surface carries no real
 * wasm and no `WebAssembly.Memory`: its memory is a plain `ArrayBuffer`
 * holder that nothing can grow, so no view over wasm linear memory is built
 * anywhere in this file and the eslint allowance list is untouched.
 *
 * The page-to-render transport is the approved packed one (HLD 24, F-202
 * AC12): the page packs its own batch with the landed `packCommands` and
 * sends the resulting ArrayBuffer as a `commands` message, and the worker
 * hands those exact bytes to the landed `writeCommands`. No test sends page
 * JSON command arrays, and the worker never repacks one.
 *
 * The expected calls, messages and byte sequences below are transcribed from
 * the approved contract before the implementation was written: the section 24
 * `FrameMessage` and `HandoffMeta` of `bulk.ts`, the stack key layout of 16
 * little-endian bytes per frame, `HLD 24`'s transfer rules, `MAX_COMMANDS`
 * 64, and the render session's viewport id 1 with its 128 MiB cache budget.
 * The sample values are the HLD 18.3 LINEAR inputs.
 *
 * The realm fixture gives every boot its own OffscreenCanvas subclass, so
 * the worker's counted `getContext` wrapper is installed once per realm
 * prototype and the module's own counters are read through that realm's
 * named probe. The worker realm's timers are recorded and never fire on
 * their own; the fallback-drain controls capture the timer callback and
 * execute it, so the drain's runtime behaviour is exercised and not just
 * its arm and cancel records.
 *
 * The stateful glue composition (`stateful: true`) reflects the actual
 * native provider contract the root's initial-selection proof recorded:
 * `apply_commands` before a stack installs succeeds and changes nothing,
 * `configure_stack` resets the selected index to zero, a `Scroll` after the
 * install moves that index, and `commit_cached_frame` refuses an index the
 * selection is not at. The constant-success mock cannot see the lost
 * initial selection; this composition can.
 *
 * Every `commands`, `show` and `release` envelope carries the generation
 * and, for `commands`, the intent captured from the worker's own replies,
 * exactly as the page contract requires: there is no unowned fallback in
 * the worker and no test sends one. A show that answers `resident: false`
 * hands the test the fresh intent whose odd decode id `2 * intent + 1` the
 * port facts reply must echo. The reply helpers observe the newest matching
 * message, so a reused correlation id in a shared queue cannot satisfy a
 * later boot's wait, and multi-boot cases keep disjoint id ranges.
 *
 * A thrown `WebAssembly.RuntimeError` from a mocked export is unit evidence
 * for the trap path only. The real wasm trap is AC26's browser case and stays
 * open in the later slices. The unit mocks are not real worker or browser
 * proof.
 */

/// <reference lib="webworker" />

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

/** The exact leaf URLs the worker imports, and the glue URL it lazy-loads. */
const BULK_URL = "/lib/ocelli-core/bulk.js";
const FRAME_CACHE_URL = "/lib/ocelli-core/frame-cache.js";
const COMMANDS_URL = "/lib/ocelli-core/commands.js";
const GENERATED_URL = "/lib/ocelli-core/generated.js";
const LOAD_URL = "/lib/ocelli-core/load.js";
const PANIC_URL = "/lib/ocelli-core/panic.js";
const OPTIONS_URL = "/lib/ocelli-core/options.js";
const ERROR_URL = "/lib/ocelli-core/ocelli-error.js";
let waveformCalls: string[] = [];
const WAVEFORM_URL = "/lib/ocelli-core/waveform.js";
const GLUE_URL = "/lib/ocelli-wasm/ocelli_wasm.js";

/** The worker module, imported through a plain string variable so the raw
 * JavaScript file needs no declaration stub in this slice. */
const WORKER_URL: string = "./render-worker.js";

/** The landed packer, for building the page side of the packed transport. */
const commandsLib = await vi.importActual<
  typeof import("../../../packages/core/src/commands.js")
>("../../../packages/core/src/commands.js");
const { packCommands, COMMAND_ID } = commandsLib;

type PackedCommandList = ReadonlyArray<
  import("../../../packages/core/src/commands.js").PackedCommand
>;

/** Fixture geometry, identities and contract constants. All are synthetic. */
const SLOT_PTR = 1024;
const PANIC_PTR = 16384;
const MEMORY_BYTES = 65536;
const PANIC_RECORD_BYTES = 528;
const CSS_WIDTH = 8;
const CSS_HEIGHT = 1;
const DPR = 2;
const EPOCH = 42;
/** 128 MiB, the approved cache budget. */
const BUDGET_BYTES = 134217728;
/** The bind session's viewport id (`StackViewport::try_identity(1)`). */
const VIEWPORT_ID = 1;
const FRAMES = 3;
const SAMPLE_LEN = 16;
/** The record's two u64 identities, transcribed from the approved layout. */
const CONTENT = 0x0102030405060708n;
const SERIES = 0x1122334455667788n;
/** The dropped count the ring fixture's header carries. */
const DROPPED = 5;
const RING_TIMER_MS = 250;
/** `ERROR_CODE.Panicked` in `errors.ts`, the fallback trap code. */
const PANIC_FALLBACK = 1;

/** The plain facts object the decode worker's record parses into. This is
 * the page-side contract shape, written out here and not produced by the
 * worker under test. */
const FACTS = {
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
  content: CONTENT,
  series: SERIES,
  parseCount: 1,
};

/** The page side of the packed transport: one batch, one buffer, packed by
 * the landed packer for the bind session's viewport. */
function packedBuffer(...commands: PackedCommandList): ArrayBuffer {
  const packed = packCommands(VIEWPORT_ID, commands);
  const buffer = new ArrayBuffer(packed.byteLength);
  new Uint8Array(buffer).set(packed);
  return buffer;
}

/** A raw packed record header, for malformed-batch controls the packer
 * itself cannot produce. */
function recordHeader(kind: number, viewport: number, payload: number): number[] {
  return [
    kind & 255,
    (kind >> 8) & 255,
    viewport & 255,
    (viewport >> 8) & 255,
    payload & 255,
    (payload >> 8) & 255,
    (payload >> 16) & 255,
    (payload >> 24) & 255,
  ];
}

function rawBatch(...chunks: number[][]): ArrayBuffer {
  const total = chunks.reduce((sum, chunk) => sum + chunk.length, 0);
  const buffer = new ArrayBuffer(total);
  const bytes = new Uint8Array(buffer);
  let at = 0;
  for (const chunk of chunks) {
    bytes.set(chunk, at);
    at += chunk.length;
  }
  return buffer;
}

interface WorkerRealm {
  onmessage: ((event: MessageEvent) => void) | null;
  __ocelliWorkerCounters?: () => {
    adapterRequests: number;
    webglContextAttempts: number;
  };
}

interface SelfPost {
  message: Record<string, unknown>;
  transfer: Transferable[] | undefined;
}

interface PortStub {
  postMessage: (message: unknown, transfer?: Transferable[]) => void;
  onmessage: ((event: MessageEvent) => void) | null;
  calls: Array<{ message: Record<string, unknown>; transfer: Transferable[] }>;
}

interface GlueConfig {
  epoch?: number;
  applied?: number;
  frameApplied?: number | (() => number);
  resident?: boolean;
  shown?: number;
  commitCode?: number;
  drainBytes?: Uint8Array;
  panicRecord?: Uint8Array;
  bindError?: string;
  trapOn?: string;
  withProbeTrigger?: boolean;
  probeTraps?: boolean;
  stateful?: boolean;
  /** The 1-based ordinal of the publish call that throws `publishError`. */
  failPublishAt?: number;
  publishError?: string;
  /** Per-publish-call failure by ordinal: the error string to throw, or
   * undefined to let the call succeed. Runs after `failPublishAt`. */
  failPublishWhen?: (publishCalls: number) => string | undefined;
  setterError?: string;
  /** The code the mock `accept_presentation_mask` returns. The default is
   * 1, accepted or applied. */
  maskCode?: number;
  /** A message the mock `accept_presentation_mask` throws before answering,
   * the allocation-refusal and trap path. */
  maskThrow?: string;
  /** F-300. The code the mock `accept_voi_lut` returns, default 1. */
  voiLutCode?: number;
  /** F-300. A glue without `accept_voi_lut`. */
  withoutVoiLut?: boolean;
}

interface GlueFixture {
  glue: Record<string, unknown>;
  calls: string[];
  commits: string[];
  frameCalls: unknown[][];
  residencies: string[];
  stackKeySnapshots: Uint8Array[];
  backing: ArrayBuffer;
  inits: () => number;
  selected: () => number;
  /** Every `accept_presentation_mask` call's own arguments, in order. */
  maskAccepts: Array<{
    ticket: number;
    len: number;
    enable: boolean;
    index: number;
    epoch: number;
    content: bigint;
  }>;
  /** F-300. Every `accept_voi_lut` call's own arguments, in order. */
  voiLutAccepts: Array<{
    ticket: number;
    len: number;
    enable: number;
    index: number;
    epoch: number;
    content: bigint;
  }>;
}

/** The 76-byte facts record is the decode worker's input, not this file's:
 * the render worker consumes the parsed plain object, so this fixture has no
 * record builder. The panic record is the one layout this test writes. */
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

/** Four little-endian f32 modality samples: the HLD 18.3 LINEAR inputs. */
function sampleBytes(): Uint8Array {
  const bytes = new Uint8Array(SAMPLE_LEN);
  const view = new DataView(bytes.buffer);
  view.setFloat32(0, -160, true);
  view.setFloat32(4, -60, true);
  view.setFloat32(8, 40, true);
  view.setFloat32(12, 240, true);
  return bytes;
}

/** The 16-byte-per-frame stack key bytes the landed `writeStack` writes:
 * series u64, instance u32, frame u32, little-endian, one frame per key. */
function stackKeyBytes(): Uint8Array {
  const bytes = new Uint8Array(FRAMES * 16);
  const view = new DataView(bytes.buffer);
  for (let index = 0; index < FRAMES; index += 1) {
    view.setBigUint64(index * 16, SERIES, true);
    view.setUint32(index * 16 + 8, 1, true);
    view.setUint32(index * 16 + 12, index, true);
  }
  return bytes;
}

/** A ring copy: 16-byte header with the dropped count at offset 12, then
 * `pending` 48-byte events. The event bodies are irrelevant here. */
function ringBytes(dropped: number, pending: number): Uint8Array {
  const bytes = new Uint8Array(16 + pending * 48);
  const view = new DataView(bytes.buffer);
  view.setUint32(0, pending, true);
  view.setUint32(4, 0, true);
  view.setUint32(8, 256, true);
  view.setUint32(12, dropped, true);
  return bytes;
}

/**
 * The mocked render glue. Its exports record their call order in `calls`,
 * which is the witness for binding order, batch application, residency,
 * commit identity and trap silence. `configure_stack` snapshots the stack
 * key bytes the landed `writeStack` really wrote into the backing.
 *
 * With `stateful: true` the mock composes the actual native provider
 * contract: an apply before the stack installs succeeds and changes
 * nothing, `configure_stack` resets the selected index to zero, a `Scroll`
 * applied after the install moves the index, and `commit_cached_frame`
 * refuses an index the selection is not at.
 */
function makeGlue(config: GlueConfig = {}): GlueFixture {
  const backing = new ArrayBuffer(MEMORY_BYTES);
  const memory = { buffer: backing };
  const calls: string[] = [];
  const commits: string[] = [];
  const frameCalls: unknown[][] = [];
  const residencies: string[] = [];
  const stackKeySnapshots: Uint8Array[] = [];
  const maskAccepts: GlueFixture["maskAccepts"] = [];
  const voiLutAccepts: GlueFixture["voiLutAccepts"] = [];
  let inits = 0;
  let nextTicket = 0;
  let selected = 0;
  let stackConfigured = false;
  let publishCalls = 0;
  const publishFailure = (): string | undefined => {
    if (config.failPublishAt !== undefined && publishCalls === config.failPublishAt) {
      return config.publishError ?? "canvas blit failed";
    }
    return config.failPublishWhen?.(publishCalls);
  };
  const write = (ptr: number, bytes: Uint8Array) => {
    new Uint8Array(backing, ptr, bytes.byteLength).set(bytes);
  };
  if (config.panicRecord !== undefined) {
    write(PANIC_PTR, config.panicRecord);
  }
  const trapIf = (name: string) => {
    if (config.trapOn === name) {
      throw new WebAssembly.RuntimeError("unreachable");
    }
  };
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
      trapIf("alloc");
      return SLOT_PTR;
    },
    bulk_ticket: () => {
      nextTicket += 1;
      calls.push("bulk_ticket");
      return nextTicket;
    },
    release_bulk: (ticket: number) => {
      calls.push(`release_bulk:${ticket}`);
      return 1;
    },
    configure_stack: (ticket: number, len: number) => {
      trapIf("configure_stack");
      stackKeySnapshots.push(
        new Uint8Array(backing.slice(SLOT_PTR, SLOT_PTR + len)),
      );
      calls.push(`configure_stack:${ticket}:${len}`);
      if (config.stateful === true) {
        stackConfigured = true;
        selected = 0;
      }
      return config.epoch ?? EPOCH;
    },
    apply_commands: (ticket: number, len: number) => {
      calls.push(`apply_commands:${ticket}:${len}`);
      trapIf("apply_commands");
      if (config.stateful === true) {
        const bytes = new Uint8Array(backing, SLOT_PTR, len);
        let applied = 0;
        for (let offset = 0; offset + 8 <= bytes.length; ) {
          const kind = bytes[offset]! | (bytes[offset + 1]! << 8);
          const payload =
            bytes[offset + 4]! |
            (bytes[offset + 5]! << 8) |
            (bytes[offset + 6]! << 16) |
            (bytes[offset + 7]! << 24);
          if (kind === COMMAND_ID.Scroll && stackConfigured) {
            selected +=
              bytes[offset + 8]! |
              (bytes[offset + 9]! << 8) |
              (bytes[offset + 10]! << 16) |
              (bytes[offset + 11]! << 24);
          }
          offset += 8 + payload;
          applied += 1;
        }
        return applied;
      }
      return config.applied ?? 1;
    },
    apply_frame_commands_with_aspect: (...args: unknown[]) => {
      calls.push("apply_frame_commands_with_aspect");
      frameCalls.push(args);
      trapIf("apply_frame_commands_with_aspect");
      if (config.frameApplied !== undefined) return typeof config.frameApplied === "function" ? config.frameApplied() : config.frameApplied;
      const len = args[1] as number;
      const view = new DataView(backing, SLOT_PTR, len);
      let count = 0;
      for (let offset = 0; offset < len; ) { count += 1; offset += 8 + view.getUint32(offset + 4, true); }
      return count;
    },
    commit_frame: (...args: unknown[]) => {
      calls.push("commit_frame");
      void args;
      return 1;
    },
    commit_selected_frame: (...args: unknown[]) => {
      calls.push("commit_selected_frame");
      void args;
      return 1;
    },
    commit_cached_frame: (
      ticket: number,
      len: number,
      viewport: number,
      columns: number,
      rows: number,
      index: number,
      epoch: number,
      content: bigint,
    ) => {
      const record = `commit_cached_frame:${ticket}:${len}:${viewport}:${columns}:${rows}:${index}:${epoch}:${content}`;
      calls.push(record);
      commits.push(record);
      if (config.stateful === true && index !== selected) {
        return 0;
      }
      return config.commitCode ?? 1;
    },
    set_frame_budget: (bytes: number) => {
      calls.push(`set_frame_budget:${bytes}`);
      return 1;
    },
    frame_resident: (
      index: number,
      epoch: number,
      content: bigint,
      columns: number,
      rows: number,
    ) => {
      const record = `frame_resident:${index}:${epoch}:${content}:${columns}:${rows}`;
      calls.push(record);
      residencies.push(record);
      return config.resident === false ? 0 : 1;
    },
    show_resident: (
      index: number,
      epoch: number,
      content: bigint,
      columns: number,
      rows: number,
    ) => {
      const record = `show_resident:${index}:${epoch}:${content}:${columns}:${rows}`;
      calls.push(record);
      residencies.push(record);
      return config.shown ?? 1;
    },
    release_series: (series: bigint) => {
      calls.push(`release_series:${series}`);
      return 1;
    },
    request_frame_pressure: () => {
      calls.push("request_frame_pressure");
      return 1;
    },
    drain_events: () => {
      calls.push("drain_events");
      return (config.drainBytes ?? ringBytes(0, 0)).slice();
    },
    bindCpuCanvas: (canvas: unknown, width: number, height: number, dpr: number) => {
      calls.push(`bindCpuCanvas:${width}:${height}:${dpr}`);
      void canvas;
      trapIf("bindCpuCanvas");
      if (config.bindError !== undefined) {
        throw config.bindError;
      }
      return undefined;
    },
    publishCpuCanvas: () => {
      calls.push("publishCpuCanvas");
      trapIf("publishCpuCanvas");
      publishCalls += 1;
      const failure = publishFailure();
      if (failure !== undefined) {
        throw failure;
      }
      return undefined;
    },
    publishCpuColor: (photometric: number) => {
      calls.push(`publishCpuColor:${photometric}`);
      trapIf("publishCpuColor");
      publishCalls += 1;
      const failure = publishFailure();
      if (failure !== undefined) {
        throw failure;
      }
      return undefined;
    },
    publishCpuInteraction: () => {
      calls.push("publishCpuInteraction");
      trapIf("publishCpuInteraction");
      publishCalls += 1;
      const failure = publishFailure();
      if (failure !== undefined) {
        throw failure;
      }
      return undefined;
    },
    setCpuInterpolation: (mode: number) => {
      calls.push(`setCpuInterpolation:${mode}`);
      trapIf("setCpuInterpolation");
      if (config.setterError !== undefined) {
        throw config.setterError;
      }
      return undefined;
    },
    // F-247's review pass 1: the ticketed mask accept, recorded whole so a
    // test reads the enable flag and the identity the worker sent.
    accept_presentation_mask: (
      ticket: number,
      len: number,
      enable: boolean,
      index: number,
      epoch: number,
      content: bigint,
    ) => {
      calls.push(`accept_presentation_mask:${ticket}:${len}:${enable}:${index}:${epoch}:${content}`);
      maskAccepts.push({ ticket, len, enable, index, epoch, content });
      trapIf("accept_presentation_mask");
      if (config.maskThrow !== undefined) {
        throw new Error(config.maskThrow);
      }
      return config.maskCode ?? 1;
    },
  };
  if (config.withoutVoiLut !== true) {
    glue.accept_voi_lut = (
      ticket: number,
      len: number,
      enable: number,
      index: number,
      epoch: number,
      content: bigint,
    ) => {
      calls.push(`accept_voi_lut:${ticket}:${len}:${enable}:${index}:${epoch}:${content}`);
      voiLutAccepts.push({ ticket, len, enable, index, epoch, content });
      return config.voiLutCode ?? 1;
    };
  }
  if (config.withProbeTrigger === true) {
    glue.panic_probe_trigger = () => {
      calls.push("panic_probe_trigger");
      if (config.probeTraps === true) {
        throw new WebAssembly.RuntimeError("armed probe");
      }
    };
  }
  return {
    glue,
    calls,
    commits,
    frameCalls,
    residencies,
    stackKeySnapshots,
    backing,
    inits: () => inits,
    selected: () => selected,
    maskAccepts,
    voiLutAccepts,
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

interface BootEntry {
  realm: WorkerRealm;
  ports: PortStub[];
  /** This boot's own cleanup correlation id, so the afterEach release never
   * collides with a test's ids and the shared queue is never ambiguous. */
  cleanupId: number;
}

/** The realms booted in this file, released by afterEach so no timer handle
 * or queued operation outlives its test. */
const live: BootEntry[] = [];
let nextCleanupId = 100000;

let selfPosts: SelfPost[] = [];
const timerRequests: number[] = [];
const timerHandles: number[] = [];
const timerCallbacks: Array<() => void> = [];
const clearedTimers: unknown[] = [];
let nextTimerHandle = 500;

/** The real timer, captured before any stub, so polling never depends on
 * the stubbed worker-realm timers. The function itself is captured, not
 * read at call time: the stub replaces `globalThis.setTimeout` before the
 * first poll runs. */
const realSetTimeout = globalThis.setTimeout.bind(globalThis);
const realSleep = (ms: number) =>
  new Promise((resolve) => {
    realSetTimeout(resolve, ms);
  });

async function boot(glue: Record<string, unknown>, pendingLibrary?: (realm: WorkerRealm) => void): Promise<WorkerRealm> {
  vi.resetModules();
  selfPosts = [];
  vi.doMock(BULK_URL, async () => {
    pendingLibrary?.(self as unknown as WorkerRealm);
    return await vi.importActual("../../../packages/core/src/bulk.js");
  });
  vi.doMock(
    FRAME_CACHE_URL,
    async () => await vi.importActual("../../../packages/core/src/frame-cache.js"),
  );
  vi.doMock(
    COMMANDS_URL,
    async () => await vi.importActual("../../../packages/core/src/commands.js"),
  );
  vi.doMock(
    GENERATED_URL,
    async () => await vi.importActual("../../../packages/core/src/generated.js"),
  );
  vi.doMock(LOAD_URL, async () => await vi.importActual("../../../packages/core/src/load.js"));
  vi.doMock(PANIC_URL, async () => await vi.importActual("../../../packages/core/src/panic.js"));
  vi.doMock(
    OPTIONS_URL,
    async () => await vi.importActual("../../../packages/core/src/options.js"),
  );
  vi.doMock(
    ERROR_URL,
    async () => await vi.importActual("../../../packages/core/src/ocelli-error.js"),
  );
  waveformCalls = [];
  vi.doMock(WAVEFORM_URL, async () => {
    const actual = await vi.importActual<typeof import("../../../packages/core/src/waveform.js")>("../../../packages/core/src/waveform.js");
    return { ...actual,
      parseWaveformRecord: (...args: Parameters<typeof actual.parseWaveformRecord>) => { waveformCalls.push("parse"); return actual.parseWaveformRecord(...args); },
      prepareWaveform: (...args: Parameters<typeof actual.prepareWaveform>) => { waveformCalls.push("prepare"); return actual.prepareWaveform(...args); },
      preflightWaveform: (...args: Parameters<typeof actual.preflightWaveform>) => { waveformCalls.push("preflight"); return actual.preflightWaveform(...args); },
      drawWaveform: (...args: Parameters<typeof actual.drawWaveform>) => { waveformCalls.push("draw"); return actual.drawWaveform(...args); },
      readWaveformPoint: (...args: Parameters<typeof actual.readWaveformPoint>) => { waveformCalls.push("read"); return actual.readWaveformPoint(...args); },
      caliperReadout: (...args: Parameters<typeof actual.caliperReadout>) => { waveformCalls.push("caliper"); return actual.caliperReadout(...args); },
    };
  });
  vi.doMock(GLUE_URL, () => glue);
  timerRequests.length = 0;
  timerHandles.length = 0;
  timerCallbacks.length = 0;
  clearedTimers.length = 0;
  vi.stubGlobal("self", {
    onmessage: null,
    postMessage: (message: unknown, transfer?: Transferable[]) => {
      selfPosts.push({ message: message as Record<string, unknown>, transfer });
    },
    addEventListener: () => undefined,
    removeEventListener: () => undefined,
  });
  // One fresh canvas class per realm: the worker installs its counted
  // `getContext` wrapper on this realm's own prototype, so re-evaluated
  // modules never nest wrappers and the counters stay per realm.
  class RealmCanvas extends StubOffscreenCanvas {}
  vi.stubGlobal("OffscreenCanvas", RealmCanvas);
  // The worker realm's timers are recorded and never fire on their own, so
  // no test can leave a live handle behind. The fallback-drain controls
  // capture the callback and execute it directly.
  vi.stubGlobal("setTimeout", (fn: unknown, ms: number) => {
    timerCallbacks.push(fn as () => void);
    timerRequests.push(ms);
    const handle = nextTimerHandle++;
    timerHandles.push(handle);
    return handle;
  });
  vi.stubGlobal("clearTimeout", (handle: unknown) => {
    clearedTimers.push(handle);
  });
  await import(WORKER_URL);
  const realm = self as unknown as WorkerRealm;
  expect(realm.onmessage).toBeTypeOf("function");
  expect(realm.__ocelliWorkerCounters).toBeTypeOf("function");
  const entry: BootEntry = { realm, ports: [], cleanupId: nextCleanupId };
  nextCleanupId += 10;
  live.push(entry);
  return realm;
}

function send(realm: WorkerRealm, data: unknown): void {
  realm.onmessage?.(new MessageEvent("message", { data }));
}

function makePort(): PortStub {
  const port: PortStub = {
    postMessage: (message, transfer) => {
      port.calls.push({
        message: message as Record<string, unknown>,
        transfer: transfer ?? [],
      });
    },
    onmessage: null,
    calls: [],
  };
  return port;
}

function sendPort(port: PortStub, data: unknown): void {
  port.onmessage?.(new MessageEvent("message", { data }));
}

/** An activating stage declares the decode generation the page staged the
 * source under; the default is the first decode generation. */
function stageMessage(overrides: Record<string, unknown> = {}): Record<string, unknown> {
  return {
    kind: "stage",
    id: 1,
    canvas: new OffscreenCanvas(CSS_WIDTH, CSS_HEIGHT),
    width: CSS_WIDTH,
    height: CSS_HEIGHT,
    dpr: DPR,
    decode: 1, sourceKind: 0,
    ...overrides,
  };
}

function sendCommands(
  realm: WorkerRealm,
  id: number,
  buffer: ArrayBuffer,
  generation: number,
  intent: number,
): void {
  send(realm, { kind: "commands", id, generation, intent, buffer });
}

/** Admit a frame presentation explicitly. This never hides a settle. */
async function armFrame(realm: WorkerRealm, relay: Record<string, unknown>, id: number, frame = 0): Promise<void> {
  send(realm, { kind: "commands", id, frame, generation: relay.generation, intent: relay.intent,
    buffer: packedBuffer({ kind: "Fit", width: 400, height: 300, columns: 4, rows: 1 }) });
  expect(await waitReply(id, "status")).toMatchObject({ ok: true });
}

/** Twelve interleaved RGB f32 triples for the 4 by 1 colour fixture. The
 * values are irrelevant to the render worker, which never reads pixels. */
function colourSampleBytes(): Uint8Array {
  const bytes = new Uint8Array(48);
  const view = new DataView(bytes.buffer);
  const triple = (pixel: number, r: number, g: number, b: number) => {
    view.setFloat32(pixel * 12, r, true);
    view.setFloat32(pixel * 12 + 4, g, true);
    view.setFloat32(pixel * 12 + 8, b, true);
  };
  triple(0, 255, 0, 0);
  triple(1, 0, 128, 255);
  triple(2, 255, 0, 0);
  triple(3, 0, 128, 255);
  return bytes;
}

/** The section 24 frame message exactly as the landed decode worker posts
 * it on the port, with a fresh copy of the payload each time. */
function frameMessage(
  frame: number,
  payload: Uint8Array = sampleBytes(),
): Record<string, unknown> {
  return {
    kind: "frame",
    frameId: frame,
    buffer: payload.slice().buffer,
    meta: { series: 1, instance: 1, frame, bytes: payload.byteLength },
  };
}

function factsMessage(
  id: number,
  frame: number,
  facts: Record<string, unknown> = { ...FACTS },
  generation = 1,
): Record<string, unknown> {
  return { kind: "facts", id, frame, facts, generation, aspect: { rowStep: 2, columnStep: 1, source: 2, status: 0, sourceFrame: frame, duplicates: 1 } };
}

/** Poll until the probe finds its message, on the real timer. */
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

/** The newest matching entry, scanned from the end, so a reused
 * correlation id in this shared queue can never satisfy a later wait. */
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

async function waitRefusal(code: string, id?: number): Promise<Record<string, unknown>> {
  return until(() => {
    return latestEntry(
      (message) =>
        message.kind === "status" &&
        message.ok === false &&
        message.code === code &&
        (id === undefined || message.id === id),
    )?.message;
  }, `a ${code} refusal`);
}

async function waitFacts(id: number, via: string): Promise<Record<string, unknown>> {
  return until(() => {
    return latestEntry(
      (message) => message.kind === "facts" && message.id === id && message.via === via,
    )?.message;
  }, `a ${via} facts relay for id ${id}`);
}

async function waitTrap(nth: number): Promise<Record<string, unknown>> {
  return until(() => {
    const found = selfPosts.filter((entry) => entry.message.kind === "trap");
    if (found.length < nth) {
      return undefined;
    }
    return found[nth - 1]!.message;
  }, `trap ${nth}`);
}

/** Bind the canvas and the port with one stage, and wait for the ok reply.
 * The stage status also returns the captured generation and intent the
 * page's first owned envelopes use. */
async function bootReady(
  fixture: GlueFixture,
  overrides: Record<string, unknown> = {},
): Promise<{ realm: WorkerRealm; port: PortStub; generation: number; intent: number }> {
  const port = makePort();
  const realm = await boot(fixture.glue);
  live[live.length - 1]!.ports.push(port);
  send(realm, stageMessage({ id: 1, port, ...overrides }));
  const reply = await waitReply(1, "status");
  expect(reply.ok).toBe(true);
  expect(reply.bound).toBe(true);
  expect(reply.staged).toBe(true);
  return {
    realm,
    port,
    generation: reply.generation as number,
    intent: reply.intent as number,
  };
}

/** A page show that must answer as a miss, returning the fresh intent the
 * page derives its odd decode id from. */
async function showMiss(
  realm: WorkerRealm,
  showId: number,
  frame: number,
  generation: number,
): Promise<number> {
  send(realm, { kind: "show", id: showId, frame, generation });
  const miss = await waitReply(showId, "status");
  expect(miss).toMatchObject({ ok: true, resident: false, frame });
  return miss.intent as number;
}

/** The page's decode request answered on the port, FIFO: the frame, then
 * its facts echoing the odd id derived from the miss's intent. The relay
 * maps back to the show's correlation id, never the decode id. */
async function deliverDecode(
  port: PortStub,
  showId: number,
  intent: number,
  frame: number,
  facts: Record<string, unknown> = { ...FACTS },
  decodeGeneration = 1,
  payload: Uint8Array = sampleBytes(),
): Promise<Record<string, unknown>> {
  sendPort(port, frameMessage(frame, payload));
  sendPort(port, factsMessage(2 * intent + 1, frame, facts, decodeGeneration));
  return waitFacts(showId, "decode");
}

/** The full decode route: show the frame as a miss under the current
 * generation, then deliver the decode response that show asked for. */
async function deliverFrame(
  realm: WorkerRealm,
  port: PortStub,
  showId: number,
  frame: number,
  generation: number,
  facts: Record<string, unknown> = { ...FACTS },
  decodeGeneration = 1,
  payload: Uint8Array = sampleBytes(),
): Promise<Record<string, unknown>> {
  const intent = await showMiss(realm, showId, frame, generation);
  return deliverDecode(port, showId, intent, frame, facts, decodeGeneration, payload);
}

/** True when any ArrayBuffer or typed-array view rides the value tree. */
function containsBuffer(value: unknown): boolean {
  if (value instanceof ArrayBuffer || ArrayBuffer.isView(value)) return true;
  if (value === null || typeof value !== "object") return false;
  return Object.values(value).some(containsBuffer);
}

function counters(realm: WorkerRealm): {
  adapterRequests: number;
  webglContextAttempts: number;
} {
  const probe = realm.__ocelliWorkerCounters;
  expect(probe).toBeTypeOf("function");
  return probe!();
}

beforeEach(() => {
  selfPosts = [];
});

afterEach(async () => {
  const realms = live.splice(0);
  for (const entry of realms) {
    // Capture this boot's current generation from its own status reply,
    // then release with it: the release envelope carries the captured
    // generation. A trapped worker answers no status and runs no release.
    entry.realm.onmessage?.(
      new MessageEvent("message", { data: { kind: "status", id: entry.cleanupId } }),
    );
    const generation = await until(() => {
      if (selfPosts.some((x) => x.message.kind === "trap" || x.message.kind === "canvas-fault")) {
        return -1;
      }
      const found = latestReply(entry.cleanupId, "status");
      return found === undefined ? undefined : (found.generation as number);
    }, "the cleanup status reply");
    if (generation >= 0) {
      entry.realm.onmessage?.(
        new MessageEvent("message", {
          data: { kind: "release", id: entry.cleanupId + 1, generation },
        }),
      );
    }
  }
  await realSleep(0);
  await realSleep(0);
});

describe("the render worker's bind and stage lifecycle", () => {
  it("binds the transferred canvas exactly once, sets the 128 MiB budget and loads one lazy instance", async () => {
    const fixture = makeGlue();
    const { realm } = await bootReady(fixture);
    expect(fixture.calls).toEqual([
      "install_panic_hook",
      "panic_record_ptr",
      "panic_record_len",
      `set_frame_budget:${BUDGET_BYTES}`,
      `bindCpuCanvas:${CSS_WIDTH}:${CSS_HEIGHT}:${DPR}`,
    ]);
    expect(fixture.inits()).toBe(1);
    // A second canvas is refused before any export call: the canvas binds
    // once per spawn, and a spawn is the page's replacement path.
    const callsBefore = fixture.calls.length;
    send(realm, stageMessage({ id: 2, canvas: new OffscreenCanvas(1, 1), width: 1, height: 1, dpr: 1, sourceKind: 0 }));
    expect(await waitRefusal("InvalidOptions", 2)).toMatchObject({ id: 2 });
    expect(fixture.calls.length).toBe(callsBefore);
    expect(fixture.inits()).toBe(1);
  });

  it("refuses a first stage without a canvas and loads no instance", async () => {
    const fixture = makeGlue();
    const realm = await boot(fixture.glue);
    send(realm, { kind: "stage", id: 1, width: 1, height: 1, dpr: 1 });
    expect(await waitRefusal("InvalidOptions", 1)).toMatchObject({ id: 1 });
    expect(fixture.inits()).toBe(0);
    expect(fixture.calls).toEqual([]);
  });

  it("refuses an activating stage that carries no decode ownership binding", async () => {
    const fixture = makeGlue();
    const { realm, port } = await bootReady(fixture);
    const callsBefore = fixture.calls.length;
    // A port-only bootstrap is not an activating stage: it binds no source.
    send(realm, { kind: "stage", id: 2, port: makePort(), sourceKind: 0 });
    expect(await waitRefusal("InvalidOptions", 2)).toMatchObject({ id: 2 });
    // A replacement stage without `decode` is refused before any source
    // state changes: the old source stays exactly as it was.
    send(realm, { kind: "stage", id: 3, sourceKind: 0 });
    expect(await waitRefusal("InvalidValue", 3)).toMatchObject({ id: 3 });
    const relay = await deliverFrame(realm, port, 4, 0, 1);
    expect(relay.generation).toBe(1);
    expect(fixture.calls.slice(callsBefore).some((call) => call.startsWith("release_series"))).toBe(false);
  });

  it("binds one port per spawn on a port-only bootstrap, and refuses a second", async () => {
    const fixture = makeGlue();
    const realm = await boot(fixture.glue);
    const first = makePort();
    send(realm, { kind: "stage", id: 1, port: first });
    expect(await waitReply(1, "status")).toMatchObject({
      ok: true,
      bound: false,
      staged: false,
      generation: 0,
    });
    // A port-only bootstrap imports nothing: the lazy instance waits for
    // the canvas bind.
    expect(fixture.inits()).toBe(0);
    expect(fixture.calls).toEqual([]);
    const second = makePort();
    send(realm, { kind: "stage", id: 2, port: second, canvas: new OffscreenCanvas(1, 1), width: 1, height: 1, dpr: 1, sourceKind: 0 });
    expect(await waitRefusal("InvalidOptions", 2)).toMatchObject({ id: 2 });
    expect(second.calls).toHaveLength(0);
    expect(fixture.inits()).toBe(0);
    // The bound port still works and the canvas still binds afterwards.
    send(realm, stageMessage({ id: 3 }));
    expect(await waitReply(3, "status")).toMatchObject({ ok: true, bound: true });
    expect(fixture.inits()).toBe(1);
  });

  it("answers a status request with bounded plain state and both counters", async () => {
    const fixture = makeGlue();
    const { realm } = await bootReady(fixture);
    send(realm, { kind: "status", id: 9 });
    expect(await waitReply(9, "status")).toEqual({
      kind: "status",
      id: 9,
      ok: true,
      bound: true,
      staged: true,
      poisoned: false,
      generation: 1,
      intent: 1,
      dropped: 0,
      counters: { adapterRequests: 0, webglContextAttempts: 0 },
    });
  });
});

describe("the render worker's commit path", () => {
  it("pairs the section 24 frame with its facts, commits at the selection and relays only after the commit", async () => {
    const fixture = makeGlue();
    const { realm, port } = await bootReady(fixture);
    // The initial show is a miss: no facts are kept yet, so the page is
    // told to decode and nothing is published. The miss reply carries the
    // fresh intent the page derives its odd decode id from.
    const intent = await showMiss(realm, 2, 0, 1);
    expect(fixture.commits).toHaveLength(0);
    expect(fixture.calls.some((call) => call.startsWith("publishCpu"))).toBe(false);

    sendPort(port, frameMessage(0));
    // The frame alone never commits and never relays: the facts that follow
    // it on the port FIFO are what authorize the commit.
    await realSleep(5);
    expect(fixture.commits).toHaveLength(0);
    expect(selfPosts.some((entry) => entry.message.kind === "facts")).toBe(false);

    sendPort(port, factsMessage(2 * intent + 1, 0));
    const relay = await waitFacts(2, "decode");
    expect(relay).toMatchObject({ kind: "facts", id: 2, frame: 0, via: "decode", generation: 1 });
    expect(relay.intent).toBe(intent);
    expect(relay.facts).toEqual(FACTS);
    // The commit carries the record identity, the record extent, the
    // selected index and the configured epoch, through the landed
    // cached-frame route.
    expect(fixture.commits).toEqual([
      `commit_cached_frame:2:16:${VIEWPORT_ID}:4:1:0:${EPOCH}:${CONTENT}`,
    ]);
    // The samples were written into the instance through the landed
    // acceptTransferredFrame copy, at the slot the mock alloc returned.
    expect(new Uint8Array(fixture.backing, SLOT_PTR, SAMPLE_LEN)).toEqual(sampleBytes());
    // The stack keys were written at full width from the record's series
    // identity and frame count.
    expect(fixture.stackKeySnapshots).toHaveLength(1);
    expect(new Uint8Array(fixture.stackKeySnapshots[0]!)).toEqual(stackKeyBytes());
    expect(fixture.calls).toContain(`configure_stack:1:${FRAMES * 16}`);
    // Still no publication: the commit does not paint.
    expect(fixture.calls.some((call) => call.startsWith("publishCpu"))).toBe(false);

    await armFrame(realm, relay, 11019, 0);
    send(realm, { kind: "settle", id: 8, frame: 0, intent: relay.intent });
    const done = await waitReply(8, "status");
    expect(done).toMatchObject({ ok: true, published: 0, generation: 1 });
    expect(fixture.calls.filter((call) => call === "publishCpuCanvas")).toHaveLength(1);
  });

  it("refuses a frame whose facts never pair with it and keeps the miss for the retried pair", async () => {
    const fixture = makeGlue();
    const { realm, port } = await bootReady(fixture);
    const intent = await showMiss(realm, 2, 0, 1);
    sendPort(port, frameMessage(1));
    sendPort(port, factsMessage(2 * intent + 1, 0));
    // The facts match the current miss exactly, but the frame that FIFO
    // preceded them names frame 1: the pairing fails, the failure maps back
    // to the owning show's correlation id, and nothing commits, relays or
    // publishes.
    // The pairing failure is a current failure: it maps back to the owning
    // show's correlation id.
    expect(await waitRefusal("frame", 2)).toMatchObject({ ok: false });
    expect(fixture.commits).toHaveLength(0);
    expect(fixture.calls.some((call) => call.startsWith("publishCpu"))).toBe(false);
    // The miss survived the failed pair, so the retried decode reuses the
    // same derived odd id and commits cleanly.
    const relay = await deliverDecode(port, 2, intent, 0);
    expect(relay.facts).toEqual(FACTS);
    expect(fixture.commits).toHaveLength(1);
  });

  it("refuses a commit the core refuses and keeps the drawn frame unpainted", async () => {
    const fixture = makeGlue({ commitCode: 0 });
    const { realm, port } = await bootReady(fixture);
    const intent = await showMiss(realm, 2, 0, 1);
    sendPort(port, frameMessage(0));
    sendPort(port, factsMessage(2 * intent + 1, 0));
    // The current failure maps back to the owning show's correlation id,
    // not to the odd decode id the port reply used. No relay exists: the
    // commit was refused.
    expect(await waitRefusal("CommitRefused", 2)).toMatchObject({ id: 2 });
    expect(fixture.commits).toEqual([
      `commit_cached_frame:2:16:${VIEWPORT_ID}:4:1:0:${EPOCH}:${CONTENT}`,
    ]);
    expect(selfPosts.some((entry) => entry.message.kind === "facts")).toBe(false);
    // Nothing is pending, so a settle for the refused frame is refused and
    // nothing publishes.
    send(realm, { kind: "settle", id: 8, frame: 0, intent: 0 });
    expect(await waitRefusal("InvalidValue", 8)).toMatchObject({ id: 8 });
    expect(fixture.calls.some((call) => call.startsWith("publishCpu"))).toBe(false);
  });

  it("refuses facts that contradict the record contract before any commit", async () => {
    const broken: Record<string, unknown>[] = [
      { ...FACTS, kind: 5 },
      { ...FACTS, sampleLen: 20 },
      { ...FACTS, columns: 0 },
      { ...FACTS, frames: 0 },
      { ...FACTS, windowCenter: "40" },
      { ...FACTS, windowWidth: Number.NaN },
      { ...FACTS, windowFn: 3 },
      { ...FACTS, invert: 2 },
      { ...FACTS, windowSource: 7 },
      // The boundaries themselves, not only a far value: the facts check
      // admits 0, 1, 2, 3 and 5 since F-300 and refuses 4, F-303's code,
      // and 6, the first code past the vocabulary, as attributes.
      { ...FACTS, windowSource: 4 },
      { ...FACTS, windowSource: 6 },
      // F-300. A VOI LUT record is monochrome and carries no window.
      { ...FACTS, windowSource: 5 },
      { ...FACTS, kind: 1, sampleLen: 48, windowSource: 5, windowCenter: 0, windowWidth: 0 },
      { ...FACTS, icc: 3 },
      { ...FACTS, icc: 2, iccKind: 0 },
      { ...FACTS, icc: 0, iccKind: 9 },
      { ...FACTS, content: 7 },
      { ...FACTS, series: "x" },
      { ...FACTS, parseCount: 0 },
    ];
    for (const facts of broken) {
      const fixture = makeGlue();
      const { realm, port } = await bootReady(fixture);
      const intent = await showMiss(realm, 2, 0, 1);
      sendPort(port, frameMessage(0));
      sendPort(port, factsMessage(2 * intent + 1, 0, facts));
      // The current failure maps back to the owning show's correlation id.
      expect(await waitRefusal("attribute", 2)).toMatchObject({ id: 2 });
      expect(fixture.commits).toHaveLength(0);
      expect(fixture.calls.some((call) => call.startsWith("publishCpu"))).toBe(false);
      // The worker stays usable: a valid retried pair still commits.
      const relay = await deliverDecode(port, 2, intent, 0);
      expect(relay.facts).toEqual(FACTS);
    }
  });

  it("admits the refused automatic window source in its facts check", async () => {
    // AC36. window_source 2 is the image's own window refused, the local
    // route's window refusal with the no-window disposition, centre 0 and
    // width 0. The samples still transfer and the page applies a request
    // window to them, so the check admits the code and the relay carries
    // the record's fields whole.
    const fixture = makeGlue();
    const { realm, port } = await bootReady(fixture);
    const intent = await showMiss(realm, 2, 0, 1);
    const relay = await deliverDecode(port, 2, intent, 0,
      { ...FACTS, windowSource: 2, windowCenter: 0, windowWidth: 0, windowIndex: 0xffffffff });
    expect(relay.facts).toMatchObject({
      windowSource: 2,
      windowCenter: 0,
      windowWidth: 0,
    });
  });

  it("admits the range window source and commits its frame, F-300", async () => {
    // F-300 AC3's record, window_source 3, the LINEAR_EXACT range window.
    const fixture = makeGlue();
    const { realm, port } = await bootReady(fixture);
    const intent = await showMiss(realm, 2, 0, 1);
    const relay = await deliverDecode(port, 2, intent, 0,
      { ...FACTS, windowSource: 3, windowCenter: 74.5, windowWidth: 149, windowFn: 1, windowIndex: 0xffffffff });
    expect(relay.facts).toMatchObject({ windowSource: 3, windowCenter: 74.5, windowWidth: 149, windowFn: 1 });
    expect(fixture.commits).toHaveLength(1);
    // No table rides the frame, so no VOI LUT accept runs.
    expect(fixture.voiLutAccepts).toHaveLength(0);
  });

  describe("a VOI LUT item's frame, F-300", () => {
    const LUT_FACTS = { ...FACTS, windowSource: 5, windowCenter: 0, windowWidth: 0, windowIndex: 0xffffffff };
    /** AC6's 8-bit item wire, PS3.3 C.11.2.1.1: declared count 4, first
     * mapped -2, 8 bits, n 4, then the f32 values 0, 85, 170, 255. */
    function voiLutWire(): ArrayBuffer {
      return Uint8Array.from([
        4, 0, 0, 0, 0xfe, 0xff, 0xff, 0xff, 8, 0, 0, 0, 4, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0xaa, 0x42, 0, 0, 0x2a, 0x43, 0, 0, 0x7f, 0x43,
      ]).buffer;
    }

    it("installs the item after the commit with the frame's identity, before the relay", async () => {
      const fixture = makeGlue();
      const { realm, port } = await bootReady(fixture);
      const intent = await showMiss(realm, 2, 0, 1);
      sendPort(port, { ...frameMessage(0), voiLut: voiLutWire() });
      sendPort(port, factsMessage(2 * intent + 1, 0, { ...LUT_FACTS }));
      const relay = await waitFacts(2, "decode");
      expect(relay.facts).toMatchObject({ windowSource: 5 });
      expect(fixture.voiLutAccepts).toEqual([
        { ticket: expect.any(Number), len: 32, enable: 1, index: 0, epoch: EPOCH, content: CONTENT },
      ]);
      const commitAt = fixture.calls.findIndex((call) => call.startsWith("commit_"));
      const acceptAt = fixture.calls.findIndex((call) => call.startsWith("accept_voi_lut"));
      expect(commitAt).toBeGreaterThanOrEqual(0);
      expect(acceptAt).toBeGreaterThan(commitAt);
    });

    it("refuses a record and wire that disagree by name, before any commit", async () => {
      for (const [message, facts] of [
        [frameMessage(0), { ...LUT_FACTS }],
        [{ ...frameMessage(0), voiLut: voiLutWire() }, { ...FACTS }],
      ] as const) {
        const fixture = makeGlue();
        const { realm, port } = await bootReady(fixture);
        const intent = await showMiss(realm, 2, 0, 1);
        sendPort(port, message);
        sendPort(port, factsMessage(2 * intent + 1, 0, facts));
        expect(await waitRefusal("voi-lut", 2)).toMatchObject({ id: 2 });
        expect(fixture.commits).toHaveLength(0);
        expect(fixture.voiLutAccepts).toHaveLength(0);
      }
    });

    it("refuses the frame by name when the session refuses its item or the glue lacks the accept", async () => {
      for (const config of [{ voiLutCode: 2 }, { voiLutCode: 0 }, { voiLutCode: 3 }, { withoutVoiLut: true }]) {
        const fixture = makeGlue(config);
        const { realm, port } = await bootReady(fixture);
        const intent = await showMiss(realm, 2, 0, 1);
        sendPort(port, { ...frameMessage(0), voiLut: voiLutWire() });
        sendPort(port, factsMessage(2 * intent + 1, 0, { ...LUT_FACTS }));
        expect(await waitRefusal("voi-lut", 2)).toMatchObject({ id: 2 });
        expect(fixture.calls.some((call) => call.startsWith("publishCpu"))).toBe(false);
        // A glue without the accept is refused before the commit, and a
        // session refusal comes after it.
        expect(fixture.commits).toHaveLength("withoutVoiLut" in config ? 0 : 1);
        // No kept record, so a later show of the frame misses and decodes
        // again rather than drawing the samples without their table.
        send(realm, { kind: "show", id: 3, generation: 1, frame: 0 });
        expect(await waitReply(3, "status")).toMatchObject({ ok: true, resident: false, frame: 0 });
      }
    });

    it("forgets an earlier kept record of the index when its new table is refused", async () => {
      // Frame 0 is first kept without a table. Its entry is then evicted,
      // the next show misses, and the redecode carries an item the session
      // refuses. A later show must miss again, not serve the old record as
      // a resident hit over samples committed without their table.
      const config: GlueConfig = { voiLutCode: 2 };
      const fixture = makeGlue(config);
      const { realm, port } = await bootReady(fixture);
      await deliverFrame(realm, port, 2, 0, 1);
      config.resident = false;
      const intent = await showMiss(realm, 3, 0, 1);
      sendPort(port, { ...frameMessage(0), voiLut: voiLutWire() });
      sendPort(port, factsMessage(2 * intent + 1, 0, { ...LUT_FACTS }));
      expect(await waitRefusal("voi-lut", 3)).toMatchObject({ id: 3 });
      config.resident = true;
      await showMiss(realm, 4, 0, 1);
    });

    it("refuses a VOI LUT field that is not a wire header", async () => {
      const fixture = makeGlue();
      const { realm, port } = await bootReady(fixture);
      await showMiss(realm, 2, 0, 1);
      sendPort(port, { ...frameMessage(0), voiLut: new ArrayBuffer(15) });
      expect(await waitRefusal("LengthMismatch")).toBeDefined();
      sendPort(port, { ...frameMessage(0), voiLut: new Uint8Array(32) });
      expect(await waitRefusal("InvalidValue")).toBeDefined();
    });
  });

  it("refuses a frame whose transfer length contradicts its handoff meta before any export", async () => {
    const fixture = makeGlue();
    const { realm, port } = await bootReady(fixture);
    const intent = await showMiss(realm, 2, 0, 1);
    // The buffer is 12 bytes and the handoff meta names 16: the mismatch is
    // refused before any export call, against the owning show's id.
    sendPort(port, {
      kind: "frame",
      frameId: 0,
      buffer: sampleBytes().slice(0, 12).buffer,
      meta: { series: 1, instance: 1, frame: 0, bytes: SAMPLE_LEN },
    });
    sendPort(port, factsMessage(2 * intent + 1, 0));
    // The frame itself fails validation before any pairing, so the refusal
    // carries no id: the frame message has none to correlate.
    expect(await waitRefusal("LengthMismatch")).toMatchObject({ ok: false });
    expect(fixture.commits).toHaveLength(0);
    expect(fixture.calls.some((call) => call.startsWith("publishCpu"))).toBe(false);
  });

  it("refuses facts whose sample length contradicts the handoff meta", async () => {
    const fixture = makeGlue();
    const { realm, port } = await bootReady(fixture);
    const intent = await showMiss(realm, 2, 0, 1);
    sendPort(port, frameMessage(0));
    sendPort(port, factsMessage(2 * intent + 1, 0, { ...FACTS, sampleLen: 20 }));
    expect(await waitRefusal("attribute", 2)).toMatchObject({ id: 2 });
    expect(fixture.commits).toHaveLength(0);
  });
});

describe("the decode source ownership", () => {
  it("drops an old-source complete pair after a replacement stage and accepts the new source", async () => {
    const fixture = makeGlue();
    const { realm, port } = await bootReady(fixture);
    send(realm, { kind: "stage", id: 20, decode: 2, sourceKind: 0 });
    expect(await waitReply(20, "status")).toMatchObject({ ok: true, generation: 2 });
    sendPort(port, frameMessage(0));
    sendPort(port, factsMessage(21, 0, { ...FACTS }, 1)); // explicitly old decode generation 1
    send(realm, { kind: "status", id: 22 });
    await waitReply(22, "status");
    expect(fixture.commits).toHaveLength(0);
    expect(selfPosts.some((x) => x.message.kind === "facts" && x.message.id === 21)).toBe(false);
    // The correct new source's complete pair is accepted, committed and
    // relayed under the new render generation, mapped to its own show id.
    const relay = await deliverFrame(realm, port, 23, 0, 2, { ...FACTS }, 2);
    expect(relay.generation).toBe(2);
    expect(relay.id).toBe(23);
    expect(fixture.commits).toHaveLength(1);
  });

  it("drops an old-source complete pair after release and reactivation", async () => {
    const fixture = makeGlue();
    const { realm, port } = await bootReady(fixture);
    await deliverFrame(realm, port, 2, 0, 1);
    send(realm, { kind: "release", id: 3, generation: 1 });
    await waitReply(3, "status");
    send(realm, { kind: "stage", id: 4, decode: 2, sourceKind: 0 });
    await waitReply(4, "status");
    sendPort(port, frameMessage(0));
    sendPort(port, factsMessage(5, 0, { ...FACTS }, 1)); // the old source's late pair
    send(realm, { kind: "status", id: 6 });
    await waitReply(6, "status");
    expect(fixture.commits).toHaveLength(1);
    expect(selfPosts.some((x) => x.message.kind === "facts" && x.message.id === 5)).toBe(false);
    const relay = await deliverFrame(realm, port, 7, 0, 2, { ...FACTS }, 2);
    expect(relay.generation).toBe(2);
    expect(fixture.commits).toHaveLength(2);
  });

  it("binds the declared decode generation across a failed decode-stage retry", async () => {
    const fixture = makeGlue();
    const { realm, port } = await bootReady(fixture);
    // A failed decode body stage and its retry desynchronize the two
    // workers' local counters, so the render generation (2) and the decode
    // generation (7) are unrelated numbers. The page declares what the
    // decode side is at, and the worker never compares the counters.
    send(realm, { kind: "stage", id: 2, decode: 7, sourceKind: 0 });
    expect(await waitReply(2, "status")).toMatchObject({ ok: true, generation: 2 });
    const intent = await showMiss(realm, 3, 0, 2);
    sendPort(port, frameMessage(0));
    sendPort(port, factsMessage(2 * intent + 1, 0, { ...FACTS }, 6)); // an earlier decode stage's record
    send(realm, { kind: "status", id: 4 });
    await waitReply(4, "status");
    expect(fixture.commits).toHaveLength(0);
    const relay = await deliverDecode(port, 3, intent, 0, { ...FACTS }, 7);
    expect(relay.generation).toBe(2);
    expect(relay.facts).toEqual(FACTS);
    expect(fixture.commits).toHaveLength(1);
  });

  it("refuses a current port facts record without any generation and maps it to the show", async () => {
    const fixture = makeGlue();
    const { realm, port } = await bootReady(fixture);
    const intent = await showMiss(realm, 3, 0, 1);
    sendPort(port, frameMessage(0));
    sendPort(port, { kind: "facts", id: 2 * intent + 1, frame: 0, facts: { ...FACTS } });
    // The raw id qualifies the envelope against the current miss, so the
    // schema refusal maps to the owning show's correlation id.
    expect(await waitRefusal("InvalidValue", 3)).toMatchObject({ id: 3 });
    expect(fixture.commits).toHaveLength(0);
    expect(fixture.calls.some((call) => call.startsWith("configure_stack"))).toBe(false);
    // The miss survives its own malformed envelope and the paired buffer
    // was consumed with it, so a sound retry commits.
    const relay = await deliverDecode(port, 3, intent, 0);
    expect(relay.id).toBe(3);
    expect(fixture.commits).toHaveLength(1);
  });
});

describe("the render worker's packed command batches", () => {
  it("applies the approved page-packed commands message once and drains once", async () => {
    const fixture = makeGlue();
    const { realm } = await bootReady(fixture);
    // The page packs its own batch and sends the buffer, transferred, with
    // the generation and intent captured from the stage status: the worker
    // applies the page's exact bytes once through the landed writeCommands
    // and answers the bounded status.
    sendCommands(realm, 20, packedBuffer({ kind: "SetWindow", centre: 40, width: 400, function: "linear" }), 1, 1);
    expect(await waitReply(20, "status")).toMatchObject({ ok: true, generation: 1 });
    expect(fixture.calls.filter((call) => call.startsWith("apply_commands:"))).toHaveLength(1);
    // Header 8 bytes plus the 17-byte SetWindow payload.
    expect(fixture.calls).toContain("alloc:25");
    expect(fixture.calls.filter((call) => call === "drain_events")).toHaveLength(1);
  });

  it("applies the page's packed selection batch before the matching commit and replays it after the stack installs", async () => {
    const fixture = makeGlue({ stateful: true });
    const { realm, port } = await bootReady(fixture);
    // The page scrubs to frame 2 before any facts exist: the packed batch
    // applies to the unconfigured viewport, where a Scroll's selection
    // cannot take effect yet, and is admitted under the stage's intent.
    sendCommands(realm, 2, packedBuffer({ kind: "Scroll", step: 2 }), 1, 1);
    expect(await waitReply(2, "status")).toMatchObject({ ok: true });
    send(realm, { kind: "show", id: 3, frame: 2, generation: 1 });
    expect(await waitReply(3, "status")).toMatchObject({ ok: true, resident: false, frame: 2 });
    // The first decode installs the stack, the admitted batch is replayed
    // between the install and the commit, and the stateful provider
    // accepts the commit at index 2 because the selection is 2.
    const relay = await deliverFrame(realm, port, 4, 2, 1);
    expect(relay.facts).toEqual(FACTS);
    const configureAt = fixture.calls.findIndex((call) => call.startsWith("configure_stack:"));
    const appliesAt = fixture.calls
      .map((call, index) => (call.startsWith("apply_commands:") ? index : -1))
      .filter((index) => index >= 0);
    const commitAt = fixture.calls.findIndex((call) => call.startsWith("commit_cached_frame:"));
    expect(appliesAt).toHaveLength(2);
    expect(appliesAt[0]!).toBeLessThan(configureAt);
    expect(appliesAt[1]!).toBeGreaterThan(configureAt);
    expect(appliesAt[1]!).toBeLessThan(commitAt);
    // Each apply was one 12-byte Scroll batch, allocated through the
    // landed writeCommands discipline.
    expect(fixture.calls.filter((call) => call === "alloc:12")).toHaveLength(2);
    expect(fixture.calls[appliesAt[0]! - 1]).toBe("bulk_ticket");
    expect(fixture.calls[appliesAt[1]! - 1]).toBe("bulk_ticket");
    expect(fixture.selected()).toBe(2);
    expect(fixture.commits).toHaveLength(1);
    expect(fixture.commits[0]).toContain(`:${VIEWPORT_ID}:4:1:2:${EPOCH}:${CONTENT}`);
    await armFrame(realm, relay, 11260, 2);
    send(realm, { kind: "settle", id: 5, frame: 2, intent: relay.intent });
    expect(await waitReply(5, "status")).toMatchObject({ ok: true, published: 2 });
  });

  it("keeps the scrub selection while the initial frame's decode is still outstanding", async () => {
    const fixture = makeGlue({ stateful: true });
    const { realm, port } = await bootReady(fixture);
    // The initial frame 0 decode is requested, then the page scrubs to 2
    // while that decode is still outstanding. The scrub batch owns the
    // intent the first miss returned.
    const firstIntent = await showMiss(realm, 2, 0, 1);
    sendCommands(realm, 3, packedBuffer({ kind: "Scroll", step: 2 }), 1, firstIntent);
    expect(await waitReply(3, "status")).toMatchObject({ ok: true });
    send(realm, { kind: "show", id: 4, frame: 2, generation: 1 });
    expect(await waitReply(4, "status")).toMatchObject({ ok: true, resident: false, frame: 2 });
    // Frame 2 arrives first: the install replays the admitted scrub and the
    // commit at index 2 succeeds against the stateful provider composition.
    const relay = await deliverFrame(realm, port, 5, 2, 1);
    expect(fixture.selected()).toBe(2);
    expect(fixture.commits).toHaveLength(1);
    expect(fixture.commits[0]).toContain(`:${VIEWPORT_ID}:4:1:2:${EPOCH}:${CONTENT}`);
    await armFrame(realm, relay, 11281, 2);
    send(realm, { kind: "settle", id: 6, frame: 2, intent: relay.intent });
    expect(await waitReply(6, "status")).toMatchObject({ ok: true, published: 2 });
    // The superseded frame 0 response arrives afterwards: its show was
    // retired by the newer one, so the whole reply is dropped before any
    // configure or commit, nothing is reported as the current request's
    // failure, and the painted frame 2 is untouched.
    sendPort(port, frameMessage(0));
    sendPort(port, factsMessage(2 * firstIntent + 1, 0));
    send(realm, { kind: "status", id: 7 });
    await waitReply(7, "status");
    expect(fixture.commits).toHaveLength(1);
    expect(fixture.calls.filter((call) => call.startsWith("publishCpu"))).toHaveLength(1);
  });

  it("refuses a packed batch larger than the 64-command cap before any export", async () => {
    const fixture = makeGlue();
    const { realm } = await bootReady(fixture);
    const callsBefore = fixture.calls.length;
    const over = Array.from({ length: 65 }, () => ({ kind: "Scroll" as const, step: 1 }));
    sendCommands(realm, 2, packedBuffer(...over), 1, 1);
    expect(await waitRefusal("InvalidValue", 2)).toMatchObject({ id: 2 });
    expect(fixture.calls.length).toBe(callsBefore);
    // 64 is the cap, not above it: the batch packs, applies once and is
    // answered by the applied count the core reports.
    const capped = Array.from({ length: 64 }, () => ({ kind: "Scroll" as const, step: 1 }));
    const fixture2 = makeGlue({ applied: 64 });
    const realm2 = await boot(fixture2.glue);
    const port2 = makePort();
    live[live.length - 1]!.ports.push(port2);
    send(realm2, stageMessage({ id: 1, port: port2 }));
    const stage2 = await waitReply(1, "status");
    sendCommands(realm2, 2, packedBuffer(...capped), stage2.generation as number, stage2.intent as number);
    expect(await waitReply(2, "status")).toMatchObject({ ok: true });
    expect(fixture2.calls.filter((call) => call.startsWith("apply_commands:"))).toHaveLength(1);
  });

  it("refuses a packed batch that is not well formed before any export call", async () => {
    const fixture = makeGlue();
    const { realm } = await bootReady(fixture);
    const callsBefore = fixture.calls.length;
    // Not an ArrayBuffer.
    send(realm, { kind: "commands", id: 2, generation: 1, intent: 1, buffer: 25 });
    expect(await waitRefusal("InvalidValue", 2)).toMatchObject({ id: 2 });
    // An unknown own key.
    send(realm, { kind: "commands", id: 3, generation: 1, intent: 1, buffer: packedBuffer({ kind: "Scroll", step: 1 }), extra: 1 });
    expect(await waitRefusal("UnknownOption", 3)).toMatchObject({ id: 3 });
    // Ends inside a record header.
    sendCommands(realm, 4, rawBatch(recordHeader(COMMAND_ID.Scroll, VIEWPORT_ID, 4).slice(0, 6)), 1, 1);
    expect(await waitRefusal("InvalidOptions", 4)).toMatchObject({ id: 4 });
    // Ends inside a record payload.
    sendCommands(realm, 5, rawBatch(recordHeader(COMMAND_ID.Scroll, VIEWPORT_ID, 4), [1, 0]), 1, 1);
    expect(await waitRefusal("InvalidOptions", 5)).toMatchObject({ id: 5 });
    // An unknown command id: a named refusal, never a coerced byte.
    sendCommands(realm, 6, rawBatch(recordHeader(999, VIEWPORT_ID, 4), [1, 0, 0, 0]), 1, 1);
    expect(await waitRefusal("InvalidOptions", 6)).toMatchObject({ id: 6 });
    // Packed for another viewport.
    sendCommands(realm, 7, rawBatch(recordHeader(COMMAND_ID.Scroll, 2, 4), [1, 0, 0, 0]), 1, 1);
    expect(await waitRefusal("InvalidValue", 7)).toMatchObject({ id: 7 });
    // A payload length that contradicts the packed table.
    sendCommands(realm, 8, rawBatch(recordHeader(COMMAND_ID.Scroll, VIEWPORT_ID, 8), [1, 0, 0, 0, 0, 0, 0, 0]), 1, 1);
    expect(await waitRefusal("InvalidValue", 8)).toMatchObject({ id: 8 });
    expect(fixture.calls.length).toBe(callsBefore);
  });

  it("refuses a batch the core refused and publishes nothing", async () => {
    const fixture = makeGlue({ applied: 0 });
    const { realm, port } = await bootReady(fixture);
    const relay = await deliverFrame(realm, port, 2, 0, 1);
    sendCommands(realm, 3, packedBuffer({ kind: "Scroll", step: 1 }), 1, relay.intent as number);
    expect(await waitRefusal("CommitRefused", 3)).toMatchObject({ id: 3 });
    expect(fixture.calls.some((call) => call.startsWith("publishCpu"))).toBe(false);
    // Samples stay pending, but the failed selection retired eligibility.
    // A successful frame transaction is the explicit recovery before settle.
    await armFrame(realm, relay, 11353, 0);
    send(realm, { kind: "settle", id: 4, frame: 0, intent: relay.intent });
    expect(await waitReply(4, "status")).toMatchObject({ ok: true, published: 0 });
    expect(fixture.calls.filter((call) => call === "publishCpuCanvas")).toHaveLength(1);
  });
});

describe("the pending publication's ownership", () => {
  it("does not settle an older pending frame after a newer show miss", async () => {
    const fixture = makeGlue();
    const { realm, port } = await bootReady(fixture);
    const relay = await deliverFrame(realm, port, 20, 0, 1);
    await armFrame(realm, relay, 12120);
    send(realm, { kind: "show", id: 21, frame: 1, generation: 1 });
    expect(await waitReply(21, "status")).toMatchObject({ ok: true, resident: false });
    // The newer show retired the current publication authority, so the
    // older settle is refused before any publisher export.
    send(realm, { kind: "settle", id: 22, frame: 0, intent: relay.intent });
    const reply = await waitReply(22, "status");
    expect(reply.ok).toBe(false);
    expect(fixture.calls.some((x) => x.startsWith("publishCpu"))).toBe(false);
  });

  it("refuses a stale intent for the same frame index a new source reused", async () => {
    const fixture = makeGlue();
    const { realm, port } = await bootReady(fixture);
    const oldRelay = await deliverFrame(realm, port, 2, 0, 1);
    // The replacement stage retires the old source's publication state and
    // re-binds the intent, so the new source's frame 0 is a new pending.
    send(realm, { kind: "stage", id: 3, decode: 2, sourceKind: 0 });
    await waitReply(3, "status");
    const newRelay = await deliverFrame(realm, port, 4, 0, 2, { ...FACTS }, 2);
    expect(newRelay.intent).not.toBe(oldRelay.intent);
    // The old settle, replayed late, carries the old intent and is refused
    // before any publisher export, even though the frame index matches.
    await armFrame(realm, newRelay, 11386, 0);
    send(realm, { kind: "settle", id: 5, frame: 0, intent: oldRelay.intent });
    expect(await waitRefusal("InvalidValue", 5)).toMatchObject({ id: 5 });
    expect(fixture.calls.filter((call) => call.startsWith("publishCpu"))).toHaveLength(0);
    // The new source's own settle owns the publication.
    send(realm, { kind: "settle", id: 6, frame: 0, intent: newRelay.intent });
    expect(await waitReply(6, "status")).toMatchObject({ ok: true, published: 0 });
    expect(fixture.calls.filter((call) => call === "publishCpuCanvas")).toHaveLength(1);
  });

  it("refuses a settle whose intent does not match the current publication", async () => {
    const fixture = makeGlue();
    const { realm, port } = await bootReady(fixture);
    const relay = await deliverFrame(realm, port, 2, 0, 1);
    await armFrame(realm, relay, 11399, 0);
    send(realm, { kind: "settle", id: 3, frame: 0, intent: (relay.intent as number) + 7 });
    expect(await waitRefusal("InvalidValue", 3)).toMatchObject({ id: 3 });
    expect(fixture.calls.some((call) => call.startsWith("publishCpu"))).toBe(false);
    // The current publication is untouched and settles under its own intent.
    send(realm, { kind: "settle", id: 4, frame: 0, intent: relay.intent });
    expect(await waitReply(4, "status")).toMatchObject({ ok: true, published: 0 });
  });
});

describe("the render worker's residency", () => {
  it("answers a resident hit from the kept facts with no second commit and republishes on settle", async () => {
    const fixture = makeGlue();
    const { realm, port } = await bootReady(fixture);
    const first = await deliverFrame(realm, port, 2, 0, 1);
    await armFrame(realm, first, 11413, 0);
    send(realm, { kind: "settle", id: 3, frame: 0, intent: first.intent });
    await waitReply(3, "status");
    const firstCommits = fixture.commits.length;
    // The return to frame 0 is answered from the cache with the stored
    // record, and the same parsed object is republished under a fresh
    // intent.
    send(realm, { kind: "show", id: 4, frame: 0, generation: 1 });
    const relay = await waitFacts(4, "resident");
    expect(relay.facts).toEqual(FACTS);
    expect(relay.intent).not.toBe(first.intent);
    expect(fixture.residencies).toEqual([
      `frame_resident:0:${EPOCH}:${CONTENT}:4:1`,
      `show_resident:0:${EPOCH}:${CONTENT}:4:1`,
    ]);
    expect(fixture.commits.length).toBe(firstCommits);
    // The resident hit does not paint either: the page settles first.
    expect(fixture.calls.filter((call) => call === "publishCpuCanvas")).toHaveLength(1);
    await armFrame(realm, relay, 11430, 0);
    send(realm, { kind: "settle", id: 5, frame: 0, intent: relay.intent });
    expect(await waitReply(5, "status")).toMatchObject({ ok: true, published: 0 });
    expect(fixture.calls.filter((call) => call === "publishCpuCanvas")).toHaveLength(2);
  });

  it("answers a residency miss with the decode request path and no show", async () => {
    const fixture = makeGlue({ resident: false });
    const { realm, port } = await bootReady(fixture);
    const first = await deliverFrame(realm, port, 2, 0, 1);
    await armFrame(realm, first, 11439, 0);
    send(realm, { kind: "settle", id: 3, frame: 0, intent: first.intent });
    await waitReply(3, "status");
    send(realm, { kind: "show", id: 4, frame: 0, generation: 1 });
    expect(await waitReply(4, "status")).toMatchObject({ ok: true, resident: false, frame: 0 });
    expect(fixture.residencies).toEqual([`frame_resident:0:${EPOCH}:${CONTENT}:4:1`]);
    expect(fixture.calls.some((call) => call.startsWith("show_resident"))).toBe(false);
    // The miss adds no publication: the settled publish from the commit
    // path is still the only one.
    expect(fixture.calls.filter((call) => call === "publishCpuCanvas")).toHaveLength(1);
  });

  it("answers a show for a never-decoded frame as a miss with no residency call", async () => {
    const fixture = makeGlue();
    const { realm } = await bootReady(fixture);
    send(realm, { kind: "show", id: 2, frame: 1, generation: 1 });
    expect(await waitReply(2, "status")).toMatchObject({ ok: true, resident: false, frame: 1 });
    expect(fixture.residencies).toEqual([]);
    expect(fixture.commits).toHaveLength(0);
  });
});

describe("the render worker's publishers", () => {
  it("publishes a colour frame through publishCpuColor(1) and never the mono path", async () => {
    const fixture = makeGlue();
    const { realm, port } = await bootReady(fixture);
    const colourFacts = { ...FACTS, kind: 1, sampleLen: 48 };
    const relay = await deliverFrame(realm, port, 2, 0, 1, colourFacts, 1, colourSampleBytes());
    expect(relay.facts).toEqual(colourFacts);
    await armFrame(realm, relay, 11467, 0);
    send(realm, { kind: "settle", id: 3, frame: 0, intent: relay.intent });
    expect(await waitReply(3, "status")).toMatchObject({ ok: true, published: 0 });
    expect(fixture.calls).toContain("publishCpuColor:1");
    expect(fixture.calls.some((call) => call === "publishCpuCanvas")).toBe(false);
    expect(fixture.calls.some((call) => call === "publishCpuInteraction")).toBe(false);
  });

  it("publishes an interaction settle for a mono frame through publishCpuInteraction", async () => {
    const fixture = makeGlue();
    const { realm, port } = await bootReady(fixture);
    const relay = await deliverFrame(realm, port, 2, 0, 1);
    await armFrame(realm, relay, 11478, 0);
    send(realm, { kind: "settle", id: 3, frame: 0, intent: relay.intent, refine: true });
    expect(await waitReply(3, "status")).toMatchObject({ ok: true, published: 0 });
    expect(fixture.calls).toContain("publishCpuInteraction");
    expect(fixture.calls.some((call) => call === "publishCpuCanvas")).toBe(false);
    // An interaction settle for a colour frame has no interaction publisher,
    // so it still publishes the colour route. The second boot keeps its own
    // id range so the shared queue never confuses the two relays.
    const fixture2 = makeGlue();
    const realm2 = await boot(fixture2.glue);
    const port2 = makePort();
    live[live.length - 1]!.ports.push(port2);
    send(realm2, stageMessage({ id: 101, port: port2 }));
    await waitReply(101, "status");
    const relay2 = await deliverFrame(realm2, port2, 102, 0, 1, { ...FACTS, kind: 1, sampleLen: 48 }, 1, colourSampleBytes());
    await armFrame(realm2, relay2, 11492, 0);
    send(realm2, { kind: "settle", id: 103, frame: 0, intent: relay2.intent, refine: true });
    expect(await waitReply(103, "status")).toMatchObject({ ok: true, published: 0 });
    expect(fixture2.calls).toContain("publishCpuColor:1");
    expect(fixture2.calls.some((call) => call === "publishCpuInteraction")).toBe(false);
  });

  it("refuses a settle that names a frame other than the current publication", async () => {
    const fixture = makeGlue();
    const { realm, port } = await bootReady(fixture);
    const relay = await deliverFrame(realm, port, 2, 0, 1);
    await armFrame(realm, relay, 11502, 0);
    send(realm, { kind: "settle", id: 3, frame: 1, intent: relay.intent });
    expect(await waitRefusal("InvalidValue", 3)).toMatchObject({ id: 3 });
    expect(fixture.calls.some((call) => call.startsWith("publishCpu"))).toBe(false);
    // The shown frame is untouched and settles normally afterwards.
    send(realm, { kind: "settle", id: 4, frame: 0, intent: relay.intent });
    expect(await waitReply(4, "status")).toMatchObject({ ok: true, published: 0 });
  });
});

describe("the render worker's replacement and release", () => {
  it("drops the old series lifetime on a replacement stage and reconfigures from the next record", async () => {
    const fixture = makeGlue();
    const { realm, port } = await bootReady(fixture);
    await deliverFrame(realm, port, 2, 0, 1);
    // A stage after the bind is the explicit replacement: the old source's
    // cached series and kept records drop before the new source is seen.
    send(realm, { kind: "stage", id: 3, decode: 2, sourceKind: 0 });
    const replacement = await waitReply(3, "status");
    expect(replacement).toMatchObject({ ok: true, bound: true, staged: true, generation: 2 });
    expect(fixture.calls).toContain(`release_series:${SERIES}`);
    expect(fixture.stackKeySnapshots).toHaveLength(1);
    // The kept record is gone, so a show is a miss again.
    send(realm, { kind: "show", id: 4, frame: 0, generation: 2 });
    expect(await waitReply(4, "status")).toMatchObject({ ok: true, resident: false });
    // The publication pending from the old source is gone with it.
    send(realm, { kind: "settle", id: 5, frame: 0, intent: 1 });
    expect(await waitRefusal("InvalidValue", 5)).toMatchObject({ id: 5 });
    // The next source configures its own stack and commits at the selection.
    const relay = await deliverFrame(realm, port, 6, 0, 2, { ...FACTS }, 2);
    expect(relay.generation).toBe(2);
    expect(fixture.stackKeySnapshots).toHaveLength(2);
    expect(fixture.commits).toHaveLength(2);
  });

  it("parks on release, drops the cached series and stops the timer until the next stage", async () => {
    const fixture = makeGlue();
    const { realm, port } = await bootReady(fixture);
    await deliverFrame(realm, port, 2, 0, 1);
    send(realm, { kind: "release", id: 3, generation: 1 });
    expect(await waitReply(3, "status")).toMatchObject({
      ok: true,
      bound: true,
      staged: false,
    });
    expect(fixture.calls).toContain(`release_series:${SERIES}`);
    send(realm, { kind: "show", id: 4, frame: 0, generation: 1 });
    expect(await waitRefusal("staged", 4)).toMatchObject({ id: 4 });
    send(realm, { kind: "settle", id: 5, frame: 0, intent: 1 });
    expect(await waitRefusal("staged", 5)).toMatchObject({ id: 5 });
    // The worker stays alive for the next display: a stage re-activates it.
    send(realm, { kind: "stage", id: 6, decode: 2, sourceKind: 0 });
    expect(await waitReply(6, "status")).toMatchObject({ ok: true, staged: true, generation: 2 });
    const relay = await deliverFrame(realm, port, 7, 0, 2, { ...FACTS }, 2);
    expect(relay.generation).toBe(2);
    expect(fixture.commits).toHaveLength(2);
  });

  it("refuses a frame arriving before any stage and preserves the empty state", async () => {
    const fixture = makeGlue();
    const port = makePort();
    const realm = await boot(fixture.glue);
    live[live.length - 1]!.ports.push(port);
    // The port is only known to the worker once a stage binds it, so this
    // frame travels the page channel's refusal path instead. Deliver it
    // after a port-only bootstrap, which binds the port without staging.
    send(realm, { kind: "stage", id: 1, port });
    await waitReply(1, "status");
    sendPort(port, frameMessage(0));
    expect(await waitRefusal("staged")).toMatchObject({ ok: false });
    // The frame message carries no RPC id by contract, so its refusal
    // names none.
    expect(selfPosts[selfPosts.length - 1]!.message.id).toBeUndefined();
    // A facts envelope before any stage has no miss to qualify against: it
    // is ignored whole, with no refusal and no effect.
    const before = selfPosts.length;
    sendPort(port, factsMessage(2, 0));
    send(realm, { kind: "status", id: 2 });
    await waitReply(2, "status");
    expect(selfPosts.slice(before).some((x) => x.message.ok === false)).toBe(false);
    expect(fixture.commits).toHaveLength(0);
  });
});

describe("the render worker's protocol hygiene", () => {
  it("never puts an ArrayBuffer, a view or a transfer list on the page channel", async () => {
    const fixture = makeGlue();
    const { realm, port } = await bootReady(fixture);
    const relay = await deliverFrame(realm, port, 2, 0, 1);
    sendCommands(realm, 30, packedBuffer({ kind: "Scroll", step: 1 }), 1, relay.intent as number);
    await waitReply(30, "status");
    await armFrame(realm, relay, 11592, 0);
    send(realm, { kind: "settle", id: 3, frame: 0, intent: relay.intent });
    await waitReply(3, "status");
    send(realm, { kind: "show", id: 4, frame: 0, generation: 1 });
    await waitFacts(4, "resident");
    send(realm, { kind: "status", id: 5 });
    await waitReply(5, "status");
    for (const entry of selfPosts) {
      expect(containsBuffer(entry.message)).toBe(false);
      expect(entry.transfer).toBeUndefined();
    }
  });

  it("refuses unknown fields with the F-230 vocabulary and calls no export", async () => {
    const fixture = makeGlue();
    const realm = await boot(fixture.glue);
    send(realm, { ...stageMessage({ id: 1 }), bogus: true });
    expect(await waitRefusal("UnknownOption", 1)).toMatchObject({ id: 1 });
    send(realm, { kind: "show", id: 2, frame: 0, extra: 1 });
    expect(await waitRefusal("UnknownOption", 2)).toMatchObject({ id: 2 });
    send(realm, { kind: "settle", id: 3, frame: 0, intent: 0, refine: true, extra: null });
    expect(await waitRefusal("UnknownOption", 3)).toMatchObject({ id: 3 });
    send(realm, { kind: "commands", id: 4, generation: 1, intent: 1, buffer: packedBuffer({ kind: "Scroll", step: 1 }), extra: 0 });
    expect(await waitRefusal("UnknownOption", 4)).toMatchObject({ id: 4 });
    send(realm, { kind: "release", id: 5, generation: 1, extra: 0 });
    expect(await waitRefusal("UnknownOption", 5)).toMatchObject({ id: 5 });
    send(realm, { kind: "status", id: 6, extra: false });
    expect(await waitRefusal("UnknownOption", 6)).toMatchObject({ id: 6 });
    expect(fixture.calls).toEqual([]);
    expect(fixture.inits()).toBe(0);
  });

  it("refuses malformed messages and value ranges with the same vocabulary", async () => {
    const fixture = makeGlue();
    const realm = await boot(fixture.glue);
    send(realm, null);
    expect(await waitRefusal("InvalidOptions")).toMatchObject({ ok: false });
    send(realm, { kind: "nonsense", id: 1 });
    expect(await waitRefusal("InvalidOptions", 1)).toMatchObject({ id: 1 });
    send(realm, { kind: "show", id: 2, frame: 4294967296 });
    expect(await waitRefusal("InvalidValue", 2)).toMatchObject({ id: 2 });
    // A missing captured ownership is a value refusal, never a fallback.
    send(realm, { kind: "show", id: 8, frame: 0 });
    expect(await waitRefusal("InvalidValue", 8)).toMatchObject({ id: 8 });
    send(realm, { kind: "release", id: 9 });
    expect(await waitRefusal("InvalidValue", 9)).toMatchObject({ id: 9 });
    send(realm, { kind: "settle", id: 3, frame: -1, intent: 0 });
    expect(await waitRefusal("InvalidValue", 3)).toMatchObject({ id: 3 });
    send(realm, { kind: "settle", id: 4, frame: 0 });
    expect(await waitRefusal("InvalidValue", 4)).toMatchObject({ id: 4 });
    send(realm, { kind: "stage", id: 5, canvas: new OffscreenCanvas(1, 1), width: 0, height: 1, dpr: 1 });
    expect(await waitRefusal("InvalidValue", 5)).toMatchObject({ id: 5 });
    send(realm, { kind: "stage", id: 6, canvas: new OffscreenCanvas(1, 1), width: 1, height: 1 });
    expect(await waitRefusal("InvalidValue", 6)).toMatchObject({ id: 6 });
    send(realm, { kind: "settle", id: 7, frame: 0, intent: 0, refine: "yes" });
    expect(await waitRefusal("InvalidValue", 7)).toMatchObject({ id: 7 });
    expect(fixture.calls).toEqual([]);
    expect(fixture.inits()).toBe(0);
  });

  it("refuses a port message that breaks the landed decode shapes", async () => {
    const fixture = makeGlue();
    const { realm, port } = await bootReady(fixture);
    const intent = await showMiss(realm, 3, 0, 1);
    sendPort(port, { kind: "nonsense" });
    expect(await waitRefusal("InvalidOptions")).toMatchObject({ ok: false });
    sendPort(port, { kind: "frame", frameId: 0, buffer: sampleBytes().buffer, meta: { series: 1, instance: 1, frame: 0, bytes: 4 }, extra: 1 });
    expect(await waitRefusal("UnknownOption")).toMatchObject({ ok: false });
    // A current facts envelope with an unknown outer key routes its schema
    // refusal to the owning show's id, never the raw odd decode id.
    sendPort(port, { kind: "facts", id: 2 * intent + 1, frame: 0, facts: FACTS, extra: 1 });
    expect(await waitRefusal("UnknownOption", 3)).toMatchObject({ id: 3 });
    expect(selfPosts.some((x) => x.message.id === 2 * intent + 1)).toBe(false);
    expect(fixture.commits).toHaveLength(0);
  });
});

describe("the render worker's counters", () => {
  it("makes zero adapter and zero WebGL2 attempts on the normal route", async () => {
    const fixture = makeGlue();
    const { realm, port } = await bootReady(fixture);
    const relay = await deliverFrame(realm, port, 2, 0, 1);
    await armFrame(realm, relay, 11673, 0);
    send(realm, { kind: "settle", id: 3, frame: 0, intent: relay.intent });
    await waitReply(3, "status");
    send(realm, { kind: "show", id: 4, frame: 0, generation: 1 });
    await waitFacts(4, "resident");
    // The named probe returns a plain copy: mutating it changes nothing.
    const probe = counters(realm);
    expect(probe).toEqual({ adapterRequests: 0, webglContextAttempts: 0 });
    probe.adapterRequests = 99;
    expect(counters(realm)).toEqual({ adapterRequests: 0, webglContextAttempts: 0 });
  });

  it("counts one adapter attempt through the arming wrapper and none without it", async () => {
    const fixture = makeGlue();
    vi.stubGlobal("navigator", {
      gpu: { requestAdapter: async () => ({}) },
    });
    const { realm } = await bootReady(fixture, { probeAdapter: true });
    expect(counters(realm)).toEqual({ adapterRequests: 1, webglContextAttempts: 0 });
    // A stage without the flag adds no attempt. This one is the explicit
    // replacement marker, which carries no canvas.
    send(realm, { kind: "stage", id: 2, decode: 2, sourceKind: 0 });
    await waitReply(2, "status");
    expect(counters(realm)).toEqual({ adapterRequests: 1, webglContextAttempts: 0 });
  });

  it("counts a WebGL2 context attempt through the counted wrapper and no 2d context", async () => {
    const fixture = makeGlue();
    const { realm } = await bootReady(fixture);
    const canvas = new OffscreenCanvas(1, 1);
    canvas.getContext("2d");
    expect(counters(realm)).toEqual({ adapterRequests: 0, webglContextAttempts: 0 });
    canvas.getContext("webgl2");
    expect(counters(realm)).toEqual({ adapterRequests: 0, webglContextAttempts: 1 });
    canvas.getContext("webgl2");
    expect(counters(realm)).toEqual({ adapterRequests: 0, webglContextAttempts: 2 });
  });
});

describe("the render worker's event ring", () => {
  it("drains the ring once per applied batch and surfaces the dropped count", async () => {
    const fixture = makeGlue({ drainBytes: ringBytes(DROPPED, 1) });
    const { realm, port } = await bootReady(fixture);
    const relay = await deliverFrame(realm, port, 2, 0, 1);
    // The commit applied no batch, so nothing drained yet.
    expect(fixture.calls.filter((call) => call === "drain_events")).toHaveLength(0);
    // A packed batch drains once, and its status reply carries the ring's
    // dropped count.
    sendCommands(realm, 3, packedBuffer({ kind: "Scroll", step: 1 }), 1, relay.intent as number);
    expect(await waitReply(3, "status")).toMatchObject({ ok: true, dropped: DROPPED });
    expect(fixture.calls.filter((call) => call === "drain_events")).toHaveLength(1);
    sendCommands(realm, 4, packedBuffer({ kind: "Scroll", step: -1 }), 1, relay.intent as number);
    expect(await waitReply(4, "status")).toMatchObject({ ok: true, dropped: DROPPED });
    expect(fixture.calls.filter((call) => call === "drain_events")).toHaveLength(2);
    // The settle applies no batch: it publishes without draining.
    await armFrame(realm, relay, 11727, 0);
    send(realm, { kind: "settle", id: 5, frame: 0, intent: relay.intent });
    expect(await waitReply(5, "status")).toMatchObject({ ok: true, published: 0, dropped: DROPPED });
    expect(fixture.calls.filter((call) => call === "drain_events")).toHaveLength(3);
    // A settle that is refused before its publication check passes drains
    // nothing.
    send(realm, { kind: "settle", id: 6, frame: 1, intent: relay.intent });
    expect(await waitRefusal("InvalidValue", 6)).toMatchObject({ id: 6 });
    expect(fixture.calls.filter((call) => call === "drain_events")).toHaveLength(3);
  });

  it("reads the dropped count as an unsigned u32", async () => {
    const fixture = makeGlue({ drainBytes: ringBytes(0x80000000, 1) });
    const { realm } = await bootReady(fixture);
    sendCommands(realm, 2, packedBuffer({ kind: "Scroll", step: 1 }), 1, 1);
    const reply = await waitReply(2, "status");
    expect(reply.dropped).toBe(2147483648);
    expect(reply.dropped).toBeGreaterThan(0);
  });

  it("arms one bounded fallback timer per active phase and cancels it on release", async () => {
    const fixture = makeGlue();
    const { realm, port } = await bootReady(fixture);
    expect(timerRequests).toEqual([RING_TIMER_MS]);
    const firstHandle = timerHandles[0];
    await deliverFrame(realm, port, 2, 0, 1);
    // The active phase holds one handle; a replacement stage does not stack
    // a second timer.
    send(realm, { kind: "stage", id: 3, decode: 2, sourceKind: 0 });
    await waitReply(3, "status");
    expect(timerRequests).toEqual([RING_TIMER_MS]);
    // The replacement stage advanced the generation: the release carries
    // the generation captured after it.
    send(realm, { kind: "release", id: 4, generation: 2 });
    await waitReply(4, "status");
    expect(clearedTimers).toEqual([firstHandle]);
    // The next stage re-arms the fallback for the new source phase.
    send(realm, { kind: "stage", id: 5, decode: 3, sourceKind: 0 });
    await waitReply(5, "status");
    expect(timerRequests).toEqual([RING_TIMER_MS, RING_TIMER_MS]);
  });

  it("executes the captured fallback drain, re-arms it and stops it on release", async () => {
    const fixture = makeGlue();
    const { realm } = await bootReady(fixture);
    expect(timerCallbacks).toHaveLength(1);
    // The captured fallback callback drains the ring and re-arms itself.
    timerCallbacks[0]!();
    expect(fixture.calls.filter((call) => call === "drain_events")).toHaveLength(1);
    expect(timerCallbacks).toHaveLength(2);
    timerCallbacks[1]!();
    expect(fixture.calls.filter((call) => call === "drain_events")).toHaveLength(2);
    expect(timerCallbacks).toHaveLength(3);
    // After release the captured callback drains nothing and does not
    // re-arm: the bounded fallback only serves an active source phase.
    send(realm, { kind: "release", id: 2, generation: 1 });
    await waitReply(2, "status");
    const drains = fixture.calls.filter((call) => call === "drain_events").length;
    timerCallbacks[2]!();
    expect(fixture.calls.filter((call) => call === "drain_events")).toHaveLength(drains);
    expect(timerCallbacks).toHaveLength(3);
  });
});

describe("command and response ownership", () => {
  const windowBatch = () => packedBuffer({ kind: "SetWindow", centre: 40, width: 400, function: "linear" });

  it("rejects an old-source packed window batch before it can reach a replacement, and accepts the current owner", async () => {
    const fixture = makeGlue();
    const first = await bootReady(fixture);
    // The replacement stage advances the source: the first source's
    // captured generation no longer owns anything.
    send(first.realm, { kind: "stage", id: 20, decode: 2, sourceKind: 0 });
    const replacement = await waitReply(20, "status");
    expect(replacement).toMatchObject({ ok: true, generation: 2 });
    send(first.realm, { kind: "commands", id: 2, generation: 1, intent: first.intent, buffer: windowBatch() });
    const reply = await waitReply(2, "status");
    expect(reply.ok).toBe(false);
    expect(fixture.calls.filter((x) => x.startsWith("apply_commands:"))).toHaveLength(0);
    // The current owner works. Its correlation id is arbitrary: a low id
    // after a high stage id is not an age.
    send(first.realm, {
      kind: "commands",
      id: 3,
      generation: replacement.generation as number,
      intent: replacement.intent as number,
      buffer: windowBatch(),
    });
    expect(await waitReply(3, "status")).toMatchObject({ ok: true });
    expect(fixture.calls.filter((x) => x.startsWith("apply_commands:"))).toHaveLength(1);
  });

  it("rejects an older-intent packed window batch after a newer show, and accepts a current-owned low id", async () => {
    const fixture = makeGlue();
    const { realm } = await bootReady(fixture);
    const olderIntent = await showMiss(realm, 2, 0, 1);
    send(realm, { kind: "show", id: 20, frame: 1, generation: 1 });
    const newer = await waitReply(20, "status");
    expect(newer).toMatchObject({ ok: true, resident: false });
    // The batch captured the older show's intent: a stale HIGH correlation
    // id refuses, because the id is a correlation, never an ownership token.
    send(realm, { kind: "commands", id: 9999, generation: 1, intent: olderIntent, buffer: windowBatch() });
    const reply = await waitReply(9999, "status");
    expect(reply.ok).toBe(false);
    expect(fixture.calls.filter((x) => x.startsWith("apply_commands:"))).toHaveLength(0);
    // The current-owned batch works with a LOW id after the high stage id.
    send(realm, { kind: "commands", id: 4, generation: 1, intent: newer.intent as number, buffer: windowBatch() });
    expect(await waitReply(4, "status")).toMatchObject({ ok: true });
    expect(fixture.calls.filter((x) => x.startsWith("apply_commands:"))).toHaveLength(1);
  });

  it("bootstraps the first owned batch from the intent the stage status returns", async () => {
    const fixture = makeGlue();
    const { realm } = await bootReady(fixture);
    send(realm, { kind: "status", id: 9 });
    const reply = await waitReply(9, "status");
    expect(reply).toMatchObject({ ok: true, generation: 1, intent: 1 });
    // The first packed batch is owned before any frame has been shown.
    send(realm, { kind: "commands", id: 10, generation: reply.generation as number, intent: reply.intent as number, buffer: packedBuffer({ kind: "Scroll", step: 1 }) });
    expect(await waitReply(10, "status")).toMatchObject({ ok: true });
    expect(fixture.calls.filter((x) => x.startsWith("apply_commands:"))).toHaveLength(1);
  });

  it("refuses a message without its captured ownership: no legacy unowned fallback", async () => {
    const fixture = makeGlue();
    const { realm, port } = await bootReady(fixture);
    const relay = await deliverFrame(realm, port, 2, 0, 1);
    // The old unowned schemas are refused, and nothing moves.
    send(realm, { kind: "commands", id: 3, buffer: windowBatch() });
    expect(await waitRefusal("InvalidValue", 3)).toMatchObject({ id: 3 });
    send(realm, { kind: "show", id: 4, frame: 0 });
    expect(await waitRefusal("InvalidValue", 4)).toMatchObject({ id: 4 });
    send(realm, { kind: "release", id: 5 });
    expect(await waitRefusal("InvalidValue", 5)).toMatchObject({ id: 5 });
    expect(fixture.calls.filter((x) => x.startsWith("apply_commands:"))).toHaveLength(0);
    // The shown frame still settles under its own intent.
    await armFrame(realm, relay, 11862, 0);
    send(realm, { kind: "settle", id: 6, frame: 0, intent: relay.intent });
    expect(await waitReply(6, "status")).toMatchObject({ ok: true, published: 0 });
  });

  it("an old source's show and release cannot act on the replacement", async () => {
    const fixture = makeGlue();
    const { realm, port } = await bootReady(fixture);
    await deliverFrame(realm, port, 2, 0, 1);
    send(realm, { kind: "stage", id: 20, decode: 2, sourceKind: 0 });
    const replacement = await waitReply(20, "status");
    expect(replacement).toMatchObject({ ok: true, generation: 2 });
    send(realm, { kind: "release", id: 21, generation: 1 });
    expect(await waitRefusal("InvalidValue", 21)).toMatchObject({ id: 21 });
    send(realm, { kind: "show", id: 22, frame: 0, generation: 1 });
    expect(await waitRefusal("InvalidValue", 22)).toMatchObject({ id: 22 });
    // The replacement source is still active and untouched.
    send(realm, { kind: "status", id: 23 });
    expect(await waitReply(23, "status")).toMatchObject({ ok: true, staged: true, generation: 2 });
    // The replacement's own show works and hands the page the next intent.
    send(realm, { kind: "show", id: 24, frame: 0, generation: 2 });
    expect(await waitReply(24, "status")).toMatchObject({ ok: true, resident: false, intent: (replacement.intent as number) + 1 });
  });

  it("does not let an obsolete same-frame decode response touch the current publication", async () => {
    const fixture = makeGlue({ stateful: true });
    const { realm, port } = await bootReady(fixture);
    // Two genuine cold misses for the same frame, each its own intent and
    // its own derived odd decode id.
    send(realm, { kind: "show", id: 10, frame: 0, generation: 1 });
    const first = await waitReply(10, "status");
    expect(first).toMatchObject({ ok: true, resident: false });
    send(realm, { kind: "show", id: 11, frame: 0, generation: 1 });
    const second = await waitReply(11, "status");
    expect(second).toMatchObject({ ok: true, resident: false });
    expect(second.intent).not.toBe(first.intent);
    // The first response is already superseded: it commits nothing and the
    // current miss is untouched.
    sendPort(port, frameMessage(0));
    sendPort(port, factsMessage(2 * (first.intent as number) + 1, 0));
    send(realm, { kind: "status", id: 12 });
    await waitReply(12, "status");
    expect(fixture.commits).toHaveLength(0);
    // The newest show is a genuine miss, because the obsolete response
    // filled no cache, and its legitimate response commits under the
    // miss's own intent, relayed to the page show id.
    send(realm, { kind: "show", id: 20, frame: 0, generation: 1 });
    const current = await waitReply(20, "status");
    expect(current).toMatchObject({ ok: true, resident: false });
    const relay = await deliverDecode(port, 20, current.intent as number, 0);
    expect(relay).toMatchObject({ id: 20, intent: current.intent, via: "decode" });
    const commits = fixture.commits.length;
    // The other outstanding response is now late: it adds no commit and
    // cannot replace or invalidate the current publication.
    sendPort(port, frameMessage(0));
    sendPort(port, factsMessage(2 * (second.intent as number) + 1, 0));
    send(realm, { kind: "status", id: 21 });
    await waitReply(21, "status");
    expect(fixture.commits.length).toBe(commits);
    // The current publication's own settle is accepted.
    await armFrame(realm, current, 11921, 0);
    send(realm, { kind: "settle", id: 22, frame: 0, intent: current.intent });
    expect(await waitReply(22, "status")).toMatchObject({ ok: true, published: 0 });
  });

  it("a resident hit retires the older outstanding miss and its late response is dropped", async () => {
    const fixture = makeGlue();
    const { realm, port } = await bootReady(fixture);
    const first = await deliverFrame(realm, port, 2, 0, 1);
    await armFrame(realm, first, 11929, 0);
    send(realm, { kind: "settle", id: 3, frame: 0, intent: first.intent });
    await waitReply(3, "status");
    // A miss for frame 1 is outstanding when the page shows the resident
    // frame 0 again.
    const missIntent = await showMiss(realm, 4, 1, 1);
    send(realm, { kind: "show", id: 5, frame: 0, generation: 1 });
    const resident = await waitFacts(5, "resident");
    expect(resident.intent).not.toBe(missIntent);
    const commits = fixture.commits.length;
    // The frame-1 response is late: the resident hit retired its miss, so
    // the reply commits nothing and reports no current failure.
    sendPort(port, frameMessage(1));
    sendPort(port, factsMessage(2 * missIntent + 1, 1));
    send(realm, { kind: "status", id: 6 });
    await waitReply(6, "status");
    expect(fixture.commits.length).toBe(commits);
    // The resident publication still settles under its own intent.
    await armFrame(realm, resident, 11946, 0);
    send(realm, { kind: "settle", id: 7, frame: 0, intent: resident.intent });
    expect(await waitReply(7, "status")).toMatchObject({ ok: true, published: 0 });
  });

  it("repaints the shown frame through owned commands and refine or final settles with no new decode", async () => {
    const fixture = makeGlue();
    const { realm, port } = await bootReady(fixture);
    const relay = await deliverFrame(realm, port, 2, 0, 1);
    const owned = { generation: 1, intent: relay.intent as number, frame: 0 };
    await armFrame(realm, relay, 11955, 0);
    send(realm, { kind: "settle", id: 3, frame: 0, intent: relay.intent });
    expect(await waitReply(3, "status")).toMatchObject({ ok: true, published: 0 });
    const publishes = () => fixture.calls.filter((x) => x.startsWith("publishCpu")).length;
    const afterFirst = publishes();
    const factsRelays = () => selfPosts.filter((x) => x.message.kind === "facts").length;
    // The publication authority survived the publish: repeated owned view
    // changes and interaction settles repaint the same shown frame with no
    // new decode, no resident reinstall and no cache commit.
    send(realm, { kind: "commands", id: 4, ...owned, buffer: packedBuffer({ kind: "SetWindow", centre: 35, width: 350, function: "linear" }) });
    expect(await waitReply(4, "status")).toMatchObject({ ok: true });
    send(realm, { kind: "settle", id: 5, frame: 0, intent: relay.intent, refine: true });
    expect(await waitReply(5, "status")).toMatchObject({ ok: true, published: 0 });
    send(realm, { kind: "commands", id: 6, ...owned, buffer: packedBuffer({ kind: "Pan", x: 2, y: -1 }) });
    expect(await waitReply(6, "status")).toMatchObject({ ok: true });
    send(realm, { kind: "commands", id: 7, ...owned, buffer: packedBuffer({ kind: "SetInvert", invert: "inverse" }) });
    expect(await waitReply(7, "status")).toMatchObject({ ok: true });
    send(realm, { kind: "settle", id: 8, frame: 0, intent: relay.intent, refine: true });
    expect(await waitReply(8, "status")).toMatchObject({ ok: true });
    // The final settle under the same token publishes the settled frame.
    send(realm, { kind: "settle", id: 9, frame: 0, intent: relay.intent });
    expect(await waitReply(9, "status")).toMatchObject({ ok: true, published: 0 });
    expect(publishes()).toBe(afterFirst + 3);
    expect(factsRelays()).toBe(1);
    expect(fixture.commits).toHaveLength(1);
    expect(fixture.residencies).toEqual([]);
    // A stale intent still refuses: retaining authority is not amnesia.
    send(realm, { kind: "settle", id: 10, frame: 0, intent: (relay.intent as number) + 1 });
    expect(await waitRefusal("InvalidValue", 10)).toMatchObject({ id: 10 });
  });

  it("recovers multiple admitted pre-stack scroll batches across later show intents", async () => {
    const fixture = makeGlue({ stateful: true });
    const { realm, port } = await bootReady(fixture);
    // The first scroll is admitted before any facts exist, under the
    // stage's intent.
    send(realm, { kind: "commands", id: 2, generation: 1, intent: 1, buffer: packedBuffer({ kind: "Scroll", step: 1 }) });
    expect(await waitReply(2, "status")).toMatchObject({ ok: true });
    // A later show advances the intent; the admitted history survives it
    // and a second current-owned batch joins it.
    const missIntent = await showMiss(realm, 3, 2, 1);
    send(realm, { kind: "commands", id: 4, generation: 1, intent: missIntent, buffer: packedBuffer({ kind: "Scroll", step: 1 }) });
    expect(await waitReply(4, "status")).toMatchObject({ ok: true });
    // The install replays the admitted same-source history as internal
    // execution: both scrolls land, so the first frame commits at
    // selection 2.
    const relay = await deliverDecode(port, 3, missIntent, 2);
    expect(fixture.selected()).toBe(2);
    expect(fixture.calls.filter((x) => x.startsWith("apply_commands:"))).toHaveLength(4);
    expect(fixture.commits).toHaveLength(1);
    expect(fixture.commits[0]).toContain(`:${VIEWPORT_ID}:4:1:2:${EPOCH}:${CONTENT}`);
    await armFrame(realm, relay, 12005, 2);
    send(realm, { kind: "settle", id: 5, frame: 2, intent: relay.intent });
    expect(await waitReply(5, "status")).toMatchObject({ ok: true, published: 2 });
  });

  it("maps decode replies and current failures back to the page show id, never the decode id", async () => {
    const fixture = makeGlue({ commitCode: 0 });
    const { realm, port } = await bootReady(fixture);
    const intent = await showMiss(realm, 30, 0, 1);
    sendPort(port, frameMessage(0));
    sendPort(port, factsMessage(2 * intent + 1, 0));
    // The current failure names the stored page show correlation id.
    expect(await waitRefusal("CommitRefused", 30)).toMatchObject({ id: 30 });
    // Nothing ever leaks the odd decode id into the page's namespace.
    expect(selfPosts.some((x) => x.message.id === 2 * intent + 1)).toBe(false);
  });
});

describe("the malformed render port's ownership", () => {
  it.each([
    ["unknown key", "UnknownOption"],
    ["invalid frame", "InvalidValue"],
    ["invalid generation", "InvalidValue"],
  ])("routes a current %s refusal to its page show and permits a sound retry", async (variant: string, code: string) => {
    const fixture = makeGlue({ stateful: true });
    const { realm, port } = await bootReady(fixture);
    const intent = await showMiss(realm, 10, 0, 1);
    const malformed = factsMessage(2 * intent + 1, 0);
    if (variant === "unknown key") malformed.extra = true;
    if (variant === "invalid frame") malformed.frame = "invalid";
    if (variant === "invalid generation") malformed.generation = "invalid";
    sendPort(port, frameMessage(0));
    sendPort(port, malformed);
    // The raw odd id qualifies the envelope against the exact current
    // miss, so the schema refusal is owned by the show's correlation id,
    // with no configure, commit or publication and no odd id on the page
    // channel.
    const reply = await waitRefusal(code);
    expect(reply.id).toBe(10);
    expect(selfPosts.some((x) => x.message.id === 2 * intent + 1)).toBe(false);
    expect(fixture.commits).toHaveLength(0);
    // The paired buffer was consumed with the malformed envelope and the
    // miss survives it, so the retried pair commits with no spurious
    // frame-loss refusal.
    const before = selfPosts.length;
    expect(await deliverDecode(port, 10, intent, 0)).toMatchObject({ id: 10 });
    expect(selfPosts.slice(before).filter((x) => x.message.ok === false)).toHaveLength(0);
    expect(fixture.commits).toHaveLength(1);
  });

  it("silently retires a stale malformed pair without disturbing the current publication", async () => {
    const fixture = makeGlue({ stateful: true });
    const { realm, port } = await bootReady(fixture);
    const old = await showMiss(realm, 10, 0, 1);
    const current = await showMiss(realm, 11, 0, 1);
    await deliverDecode(port, 11, current, 0);
    await armFrame(realm, { generation: 1, intent: current }, 12060, 0);
    send(realm, { kind: "settle", id: 12, frame: 0, intent: current });
    expect(await waitReply(12, "status")).toMatchObject({ ok: true });
    const before = selfPosts.length;
    sendPort(port, frameMessage(0));
    sendPort(port, { ...factsMessage(2 * old + 1, 0), extra: true });
    send(realm, { kind: "status", id: 40 });
    await waitReply(40, "status");
    // The stale envelope's raw id matches no current miss: it is ignored
    // whole with its FIFO frame. No refusal, no raw id, no commit, and the
    // current publication's authority is untouched.
    expect(selfPosts.slice(before).filter((x) => x.message.ok === false)).toHaveLength(0);
    expect(fixture.commits).toHaveLength(1);
    send(realm, { kind: "settle", id: 41, frame: 0, intent: current });
    expect(await waitReply(41, "status")).toMatchObject({ ok: true });
  });

  it("ignores a facts envelope whose raw id matches no current miss", async () => {
    const fixture = makeGlue();
    const { realm, port } = await bootReady(fixture);
    // No show has ever run, so nothing the envelope carries can correlate.
    const before = selfPosts.length;
    sendPort(port, frameMessage(0));
    sendPort(port, factsMessage(3, 0));
    send(realm, { kind: "status", id: 2 });
    await waitReply(2, "status");
    expect(selfPosts.slice(before).filter((x) => x.message.ok === false)).toHaveLength(0);
    expect(fixture.commits).toHaveLength(0);
    expect(selfPosts.slice(before).some((x) => x.message.kind === "facts")).toBe(false);
    // The same silence for an envelope that only misses the current miss's
    // derived id, with a genuine miss outstanding.
    const intent = await showMiss(realm, 5, 0, 1);
    sendPort(port, frameMessage(0));
    sendPort(port, factsMessage(2 * intent + 3, 0));
    send(realm, { kind: "status", id: 6 });
    await waitReply(6, "status");
    expect(selfPosts.slice(before).filter((x) => x.message.ok === false)).toHaveLength(0);
    expect(fixture.commits).toHaveLength(0);
    // The current miss survives the ignored envelope and commits normally.
    const relay = await deliverDecode(port, 5, intent, 0);
    expect(relay).toMatchObject({ id: 5 });
    expect(fixture.commits).toHaveLength(1);
  });

  it("carries the retained publication intent on every successful settle status", async () => {
    const fixture = makeGlue();
    const { realm, port } = await bootReady(fixture);
    const relay = await deliverFrame(realm, port, 2, 0, 1);
    await armFrame(realm, relay, 12107, 0);
    send(realm, { kind: "settle", id: 3, frame: 0, intent: relay.intent });
    // The settle status restates the retained publication's own intent and
    // the current generation: it mints no new intent and commits nothing.
    expect(await waitReply(3, "status")).toMatchObject({
      ok: true,
      published: 0,
      intent: relay.intent,
      generation: 1,
    });
    send(realm, { kind: "settle", id: 4, frame: 0, intent: relay.intent, refine: true });
    expect(await waitReply(4, "status")).toMatchObject({ ok: true, intent: relay.intent });
  });

  it("does not let facts for a rejected frame borrow the older held pair and accepts a sound retry", async () => {
    const fixture = makeGlue({ stateful: true });
    const { realm, port } = await bootReady(fixture);
    const intent = await showMiss(realm, 20, 0, 1);
    // Two same-extent same-index frames with distinct bytes, so no extent
    // guard can tell an adopted payload from the real one.
    const a = new Uint8Array(new Float32Array([10, 11, 12, 13]).buffer);
    const b = new Uint8Array(new Float32Array([21, 22, 23, 24]).buffer);
    sendPort(port, frameMessage(0, a));
    // Frame B is rejected for an unknown outer key: the refusal is idless
    // and the older held buffer A retires with it.
    sendPort(port, { ...frameMessage(0, b), extra: true });
    expect(await waitRefusal("UnknownOption")).not.toHaveProperty("id");
    // The current facts for B find no held pair: the refusal maps to the
    // owning show's correlation id, nothing commits and nothing publishes.
    sendPort(port, factsMessage(2 * intent + 1, 0));
    send(realm, { kind: "status", id: 30 });
    await waitReply(30, "status");
    expect(fixture.commits).toHaveLength(0);
    expect(await waitRefusal("frame", 20)).toMatchObject({ id: 20 });
    expect(selfPosts.some((x) => x.message.id === 2 * intent + 1)).toBe(false);
    // The miss survived both rejections, so a fresh complete B pair under
    // the same intent commits B's own bytes and settles.
    const relay = await deliverDecode(port, 20, intent, 0, { ...FACTS }, 1, b);
    expect(relay).toMatchObject({ id: 20 });
    expect(fixture.commits).toHaveLength(1);
    expect(new Uint8Array(fixture.backing, SLOT_PTR, SAMPLE_LEN)).toEqual(b);
    await armFrame(realm, { generation: 1, intent }, 12147, 0);
    send(realm, { kind: "settle", id: 31, frame: 0, intent });
    expect(await waitReply(31, "status")).toMatchObject({ ok: true });
  });

  it("reports a valid successor's orphan loss and keeps the replacement pair usable", async () => {
    const fixture = makeGlue();
    const { realm, port } = await bootReady(fixture);
    const intent = await showMiss(realm, 3, 0, 1);
    // A held frame whose facts never arrive is dropped by its valid
    // successor, and the loss is reported idlessly as before.
    const predecessor = sampleBytes();
    const successor = new Uint8Array(new Float32Array([21, 22, 23, 24]).buffer);
    expect(successor).not.toEqual(predecessor);
    sendPort(port, frameMessage(0, predecessor));
    sendPort(port, frameMessage(0, successor));
    expect(await waitRefusal("frame")).not.toHaveProperty("id");
    // Complete the already-held successor directly. Sending another frame
    // here would hide a branch that wrongly discarded this successor.
    sendPort(port, factsMessage(2 * intent + 1, 0));
    const relay = await waitFacts(3, "decode");
    expect(relay).toMatchObject({ id: 3 });
    expect(fixture.commits).toHaveLength(1);
    expect(new Uint8Array(fixture.backing, SLOT_PTR, SAMPLE_LEN)).toEqual(successor);
  });
});

describe("the render worker's trap path", () => {
  it("reports a wasm trap from the cached panic record and goes permanently silent", async () => {
    const fixture = makeGlue({
      trapOn: "publishCpuCanvas",
      panicRecord: panicRecordBytes(1, "panicked at probe.rs:7:5"),
    });
    const { realm, port } = await bootReady(fixture);
    const relay = await deliverFrame(realm, port, 2, 0, 1);
    await armFrame(realm, relay, 12181);
    const callsBefore = fixture.calls.length;
    send(realm, { kind: "settle", id: 3, frame: 0, intent: relay.intent });
    expect(await waitTrap(1)).toEqual({ kind: "trap", code: 1 });
    // The trapping export is the LAST export call. No publish succeeded and
    // no release ran after the trap.
    expect(fixture.calls.length).toBe(callsBefore + 1);
    expect(fixture.calls[fixture.calls.length - 1]).toBe("publishCpuCanvas");
    // Every later message answers the same plain trap code, still with no
    // export call, because recovery is owner respawn.
    send(realm, stageMessage({ id: 4 }));
    expect(await waitTrap(2)).toEqual({ kind: "trap", code: 1 });
    send(realm, { kind: "show", id: 5, frame: 0, generation: 1 });
    expect(await waitTrap(3)).toEqual({ kind: "trap", code: 1 });
    send(realm, { kind: "status", id: 6 });
    expect(await waitTrap(4)).toEqual({ kind: "trap", code: 1 });
    sendPort(port, frameMessage(0));
    sendPort(port, factsMessage(7, 0));
    expect(await waitTrap(5)).toEqual({ kind: "trap", code: 1 });
    expect(fixture.calls.length).toBe(callsBefore + 1);
  });

  it("reports the fallback code when the trapped instance left no readable record", async () => {
    const fixture = makeGlue({ trapOn: "bindCpuCanvas" });
    const realm = await boot(fixture.glue);
    send(realm, stageMessage({ id: 1 }));
    expect(await waitTrap(1)).toEqual({ kind: "trap", code: PANIC_FALLBACK });
    expect(fixture.calls[fixture.calls.length - 1]).toBe(`bindCpuCanvas:${CSS_WIDTH}:${CSS_HEIGHT}:${DPR}`);
  });

  it("never calls a probe trigger the production build does not export", async () => {
    const fixture = makeGlue();
    const { realm } = await bootReady(fixture);
    // An explicit replacement stage, which carries no canvas.
    send(realm, { kind: "stage", id: 2, decode: 2, sourceKind: 0 });
    expect(await waitReply(2, "status")).toMatchObject({ ok: true, generation: 2 });
    expect(fixture.calls.some((call) => call === "panic_probe_trigger")).toBe(false);
  });

  it("traps at the arming point after the bind succeeds on a probe build", async () => {
    const fixture = makeGlue({
      withProbeTrigger: true,
      probeTraps: true,
      panicRecord: panicRecordBytes(1, "panicked at probe.rs:7:5"),
    });
    const realm = await boot(fixture.glue);
    send(realm, stageMessage({ id: 1 }));
    // The reply names the location the worker read out of the record,
    // evidence only a parsed record carries.
    expect(await waitTrap(1)).toEqual({ kind: "trap", code: 1, recorded: "probe.rs:7:5" });
    expect(fixture.calls).toEqual([
      "install_panic_hook",
      "panic_record_ptr",
      "panic_record_len",
      `set_frame_budget:${BUDGET_BYTES}`,
      `bindCpuCanvas:${CSS_WIDTH}:${CSS_HEIGHT}:${DPR}`,
      "panic_probe_trigger",
    ]);
  });

  it("skips the arming point when the page's consumed flag disarms the stage", async () => {
    // The page's one-shot arming flag is consumed by the first spawn, so
    // every later spawn's activating stage states testTrap false. The
    // served module still exports the probe and the disarmed bind calls
    // none of it, which is what lets the respawned pair rebind and show.
    const fixture = makeGlue({ withProbeTrigger: true });
    const realm = await boot(fixture.glue);
    send(realm, stageMessage({ id: 1, testTrap: false }));
    expect(await waitReply(1, "status")).toMatchObject({ ok: true, bound: true });
    expect(fixture.calls.some((call) => call === "panic_probe_trigger")).toBe(false);
  });

  it("refuses a stage testTrap that is not a boolean", async () => {
    const fixture = makeGlue({ withProbeTrigger: true });
    const realm = await boot(fixture.glue);
    send(realm, stageMessage({ id: 1, testTrap: "yes" }));
    expect(await waitRefusal("InvalidValue", 1)).toMatchObject({ id: 1 });
    expect(fixture.calls.some((call) => call === "bindCpuCanvas")).toBe(false);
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


describe("aspect companion ownership", () => {
  it("refuses current missing/malformed companions under the owning show and recovers", async () => {
    for (const aspect of [undefined, { rowStep: 0 }, { rowStep: 2, columnStep: 1, source: 2, status: 0, sourceFrame: 99, duplicates: 1 }]) {
      const fixture = makeGlue(); const { realm, port } = await bootReady(fixture);
      const intent = await showMiss(realm, 200, 0, 1);
      sendPort(port, frameMessage(0));
      sendPort(port, { ...factsMessage(2 * intent + 1, 0), aspect });
      await waitRefusal("attribute", 200);
      expect(fixture.commits).toHaveLength(0);
      expect((await deliverDecode(port, 200, intent, 0)).aspect).toEqual({ rowStep: 2, columnStep: 1, source: 2, status: 0, sourceFrame: 0, duplicates: 1 });
    }
  });
});


it("keeps each resident frame's aspect and ignores an unowned malformed companion", async () => {
  const fixture = makeGlue(); const { realm, port } = await bootReady(fixture);
  const first = await showMiss(realm, 200, 0, 1);
  sendPort(port, frameMessage(0));
  sendPort(port, factsMessage(2 * first + 1, 0));
  const a = await waitFacts(200, "decode");
  const second = await showMiss(realm, 202, 1, 1);
  sendPort(port, frameMessage(1));
  const aspectB = { rowStep: 1, columnStep: 2, source: 2, status: 0, sourceFrame: 1, duplicates: 1 };
  sendPort(port, { ...factsMessage(2 * second + 1, 1), aspect: aspectB });
  expect((await waitFacts(202, "decode")).aspect).toEqual(aspectB);
  const before = selfPosts.length;
  sendPort(port, { kind: "facts", id: 2 * first + 1, frame: 0, aspect: null });
  await realSleep(5);
  expect(selfPosts.length).toBe(before);
  send(realm, { kind: "show", id: 204, frame: 0, generation: 1 });
  const restored = await waitFacts(204, "resident");
  expect(restored.aspect).toEqual(a.aspect);
  expect(restored.facts).toEqual(a.facts);
  expect(fixture.commits).toHaveLength(2);
});


it("ignores stale-source malformed aspect before current validation and preserves current retry", async () => {
  const fixture = makeGlue(); const { realm, port } = await bootReady(fixture);
  const intent = await showMiss(realm, 200, 0, 1);
  sendPort(port, frameMessage(0));
  const before = selfPosts.length;
  sendPort(port, { ...factsMessage(2 * intent + 1, 0, { ...FACTS }, 2), aspect: null });
  await realSleep(5);
  expect(selfPosts.length).toBe(before);
  expect(fixture.commits).toHaveLength(0);
  expect((await deliverDecode(port, 200, intent, 0)).aspect).toMatchObject({ rowStep: 2, sourceFrame: 0 });
});


describe("frame transaction publication eligibility", () => {
  it("refuses settle until a nonempty owned frame transaction and keeps successful repeated settle", async () => {
    const fixture = makeGlue(); const { realm, port } = await bootReady(fixture);
    const relay = await deliverFrame(realm, port, 200, 0, 1);
    send(realm, { kind: "settle", id: 202, frame: 0, intent: relay.intent });
    await waitRefusal("InvalidValue", 202);
    expect(fixture.calls.some(c => c.startsWith("publishCpu"))).toBe(false);
    send(realm, { kind: "commands", id: 203, frame: 0, generation: 1, intent: relay.intent, buffer: new ArrayBuffer(0) });
    expect(await waitReply(203, "status")).toMatchObject({ ok: true });
    expect(fixture.frameCalls).toHaveLength(0);
    send(realm, { kind: "settle", id: 204, frame: 0, intent: relay.intent });
    await waitRefusal("InvalidValue", 204);
    await armFrame(realm, relay, 206);
    expect(fixture.frameCalls).toHaveLength(1);
    expect(fixture.frameCalls[0]?.slice(2)).toEqual([0, EPOCH, CONTENT, 4, 1, 2, 1]);
    for (const id of [208, 210]) {
      send(realm, { kind: "settle", id, frame: 0, intent: relay.intent, refine: id === 210 });
      expect(await waitReply(id, "status")).toMatchObject({ ok: true, published: 0 });
    }
  });
  it("disarms current native failure, recovers, and ignores unowned failure without disarming", async () => {
    let refused = false;
    const fixture = makeGlue({ frameApplied: () => refused ? 0 : 1 }); const { realm, port } = await bootReady(fixture);
    const relay = await deliverFrame(realm, port, 200, 0, 1);
    await armFrame(realm, relay, 202);
    refused = true;
    send(realm, { kind: "commands", id: 204, frame: 0, generation: 1, intent: relay.intent,
      buffer: packedBuffer({ kind: "Zoom", factor: 2 }) });
    await waitRefusal("CommitRefused", 204);
    send(realm, { kind: "settle", id: 206, frame: 0, intent: relay.intent });
    await waitRefusal("InvalidValue", 206);
    refused = false;
    await armFrame(realm, relay, 208);
    const wrongs = [{ frame: 1 }, { frame: undefined }, { frame: -1 }, { generation: 2 }, { intent: Number(relay.intent) + 1 },
      { extra: true }, { content: CONTENT }, { aspect: { rowStep: 999 } }];
    for (const [index, wrong] of wrongs.entries()) {
      const id = 210 + index * 2;
      send(realm, { kind: "commands", id, frame: 0, generation: 1, intent: relay.intent,
        buffer: packedBuffer({ kind: "Zoom", factor: 2 }), ...wrong });
      const unknown = "extra" in wrong || "content" in wrong || "aspect" in wrong;
      await waitRefusal(unknown ? "UnknownOption" : "InvalidValue", id);
    }
    send(realm, { kind: "settle", id: 230, frame: 0, intent: relay.intent });
    expect(await waitReply(230, "status")).toMatchObject({ ok: true, published: 0 });
  });
});


it("refuses a missing frame export without fallback and clears operation context before selection", async () => {
  const fixture = makeGlue(); delete fixture.glue.apply_frame_commands_with_aspect;
  const { realm, port } = await bootReady(fixture);
  const relay = await deliverFrame(realm, port, 200, 0, 1);
  send(realm, { kind: "commands", id: 202, frame: 0, generation: 1, intent: relay.intent,
    buffer: packedBuffer({ kind: "Zoom", factor: 2 }) });
  await waitRefusal("ExportUnavailable", 202);
  expect(fixture.calls.some(call => call.startsWith("apply_commands:"))).toBe(false);
  expect(fixture.calls.some(call => call.startsWith("release_bulk:"))).toBe(true);
  send(realm, { kind: "settle", id: 204, frame: 0, intent: relay.intent });
  await waitRefusal("InvalidValue", 204);
  sendCommands(realm, 206, packedBuffer({ kind: "Scroll", step: 0 }), 1, Number(relay.intent));
  expect(await waitReply(206, "status")).toMatchObject({ ok: true });
  expect(fixture.calls.filter(call => call.startsWith("apply_commands:"))).toHaveLength(1);
});

it("retires eligibility before current selection and before a qualified empty frame attempt", async () => {
  const fixture = makeGlue(); const { realm, port } = await bootReady(fixture);
  const relay = await deliverFrame(realm, port, 200, 0, 1);
  await armFrame(realm, relay, 202);
  sendCommands(realm, 204, packedBuffer({ kind: "Scroll", step: 0 }), 1, Number(relay.intent));
  expect(await waitReply(204, "status")).toMatchObject({ ok: true });
  send(realm, { kind: "settle", id: 206, frame: 0, intent: relay.intent });
  await waitRefusal("InvalidValue", 206);
  await armFrame(realm, relay, 208);
  const calls = fixture.frameCalls.length;
  send(realm, { kind: "commands", id: 210, frame: 0, generation: 1, intent: relay.intent, buffer: new ArrayBuffer(0) });
  expect(await waitReply(210, "status")).toMatchObject({ ok: true });
  expect(fixture.frameCalls).toHaveLength(calls);
  send(realm, { kind: "settle", id: 212, frame: 0, intent: relay.intent });
  await waitRefusal("InvalidValue", 212);
  await armFrame(realm, relay, 214);
  send(realm, { kind: "settle", id: 216, frame: 0, intent: relay.intent });
  expect(await waitReply(216, "status")).toMatchObject({ ok: true });
});

function waveformWire(values = [0.5, -1.5, 1], options: { frequency?: number; parseCount?: number | null; padding?: boolean } = {}) {
  const header = { samplingFrequency: options.frequency ?? 500, samples: values.length,
    multiplexGroupLabel: "synthetic", sampleInterpretation: "SS", bitsAllocated: 16,
    displayScaleMmPerS: null, paddingValue: options.padding ? 0x8000 : null,
    channels: [{ label: "II", unit: "mV", timeOffsetSeconds: 0, status: null },
      { label: "raw", unit: "", timeOffsetSeconds: 0, status: "UNCALIBRATED" }],
    ...(options.parseCount === null ? {} : { parseCount: options.parseCount ?? 1 }) };
  const json = new TextEncoder().encode(JSON.stringify(header)), length = Math.ceil(json.length / 4) * 4;
  const buffer = new ArrayBuffer(8 + length + values.length * 8), bytes = new Uint8Array(buffer), words = new DataView(buffer);
  bytes.set([87,70,77,49]); words.setUint32(4, length, true); bytes.fill(32, 8, 8 + length); bytes.set(json, 8);
  for (let index = 0; index < values.length; index += 1) {
    words.setFloat32(8 + length + index * 4, values[index]!, true);
    words.setFloat32(8 + length + (values.length + index) * 4, 7, true);
  }
  return buffer;
}
function recordingWaveContext() {
  const state: Record<string, unknown> = { font: "10px monospace" }, stack: Record<string, unknown>[] = [];
  const fills = vi.fn(), strokes = vi.fn(), measured = vi.fn();
  const methods: Record<string, (...args: unknown[]) => unknown> = {
    save: () => { stack.push({ ...state }); }, restore: () => { Object.assign(state, stack.pop()); },
    measureText: text => { measured(text); return { width: String(text).length * 7 }; },
    fillRect: (...args) => fills(...args), stroke: () => strokes(state.strokeStyle),
    fillText: vi.fn(), moveTo: vi.fn(), lineTo: vi.fn(), beginPath: vi.fn(), setTransform: vi.fn(), setLineDash: vi.fn(),
  };
  const context = new Proxy(state, { get: (target, key) => methods[String(key)] ?? target[String(key)],
    set: (target, key, value) => { target[String(key)] = value; return true; } });
  return { context, fills, strokes, measured };
}
async function waveformReady(options: { wire?: ArrayBuffer; decode?: number; invalidExtent?: boolean } = {}) {
  const fixture = makeGlue(), drawing = recordingWaveContext();
  const port = makePort(), realm = await boot(fixture.glue), canvas = new OffscreenCanvas(300, 150);
  Object.defineProperty(canvas, "getContext", { value: () => drawing.context });
  // Native binding's hand-stated actual device output, distinct from the
  // stale300x150 placeholder. No product CSS*DPR inference is exercised.
  const original = fixture.glue.bindCpuCanvas as (canvas: OffscreenCanvas, width: number, height: number, dpr: number) => void;
  fixture.glue.bindCpuCanvas = (bound: OffscreenCanvas, width: number, height: number, dpr: number) => {
    original(bound, width, height, dpr); bound.width = options.invalidExtent ? 0 : 800; bound.height = 600;
  };
  live[live.length - 1]!.ports.push(port);
  send(realm, stageMessage({ canvas, width: 400, height: 300, dpr: 2, port, sourceKind: 1, decode: options.decode ?? 1 }));
  await waitReply(1, "status"); const intent = await showMiss(realm, 2, 0, 1);
  sendPort(port, { kind: "waveform", id: 2 * intent + 1, frame: 0, decodeGeneration: options.decode ?? 1, buffer: options.wire ?? waveformWire() });
  return { fixture, drawing, port, realm, canvas, intent };
}
async function waveRelay(id = 2) { return waitReply(id, "waveform"); }
function ecgBatch(id: number, relay: Record<string, unknown>, extra: Record<string, unknown> = {}) {
  return { kind: "ecg-view", id, generation: relay.generation, intent: relay.intent, frame: 0,
    view: relay.view, readout: null, caliper: null, ...extra };
}

describe("source-owned waveform renderer", () => {
  it("prepares once, relays exact plain metadata with ACTUAL device extent, then acknowledges only a real true draw", async () => {
    const h = await waveformReady(), relay = await waveRelay();
    expect(Object.keys(relay).sort()).toEqual(["decodeGeneration", "deviceHeight", "deviceWidth", "frame", "generation", "id", "intent", "kind", "metadata", "view"]);
    expect(relay).toMatchObject({ id: 2, frame: 0, generation: 1, decodeGeneration: 1, deviceWidth: 800, deviceHeight: 600,
      metadata: { channels: [{ label: "II", unit: "mV", status: null }, { label: "raw", unit: "", status: "UNCALIBRATED" }], parseCount: 1 } });
    expect(h.drawing.fills).not.toHaveBeenCalled();
    send(h.realm, ecgBatch(3, relay));
    expect(await waitReply(3, "ecg-view")).toEqual({ kind: "ecg-view", id: 3, ok: true, generation: 1, intent: h.intent, frame: 0, drawn: true, readout: null, caliper: null });
    send(h.realm, ecgBatch(4, relay, { view: { ...(relay.view as object), lineWidth: 2 } })); await waitReply(4, "ecg-view");
    expect(waveformCalls.filter(c => c === "parse")).toHaveLength(1); expect(waveformCalls.filter(c => c === "prepare")).toHaveLength(1);
    expect(h.drawing.strokes.mock.calls.some(call => call[0] === "#ffffff")).toBe(true);
    expect(h.fixture.calls.some(c => c.startsWith("publishCpu") || c.startsWith("configure_stack") || c.startsWith("commit_cached"))).toBe(false);
    expect(counters(h.realm)).toEqual({ adapterRequests: 0, webglContextAttempts: 0 });
    expect(timerRequests).toEqual([]);
    expect(selfPosts.every(entry => !containsBuffer(entry.message) && entry.transfer === undefined)).toBe(true);
  });

  it("retains a same-source old-show sole delivery and answers ONLY the latest show, then reuses the held record", async () => {
    const fixture = makeGlue(), drawing = recordingWaveContext(), realm = await boot(fixture.glue), port = makePort(), canvas = new OffscreenCanvas(800,600);
    Object.defineProperty(canvas, "getContext", { value: () => drawing.context });
    live[live.length - 1]!.ports.push(port); send(realm, stageMessage({ canvas, port, sourceKind: 1 })); await waitReply(1, "status");
    const old = await showMiss(realm, 2, 0, 1), latest = await showMiss(realm, 3, 0, 1);
    sendPort(port, { kind: "waveform", id: 2 * old + 1, frame: 0, decodeGeneration: 1, buffer: waveformWire() });
    const relay = await waveRelay(3); expect(relay.intent).toBe(latest); expect(selfPosts.some(entry => entry.message.kind === "waveform" && entry.message.id === 2)).toBe(false);
    send(realm, { kind: "show", id: 4, frame: 0, generation: 1 }); const resident = await waveRelay(4);
    expect(resident.intent).toBe(latest + 1); expect(waveformCalls.filter(c => c === "parse")).toHaveLength(1);
    send(realm, ecgBatch(5, relay)); await waitRefusal("InvalidValue", 5);
    send(realm, ecgBatch(6, resident)); expect((await waitReply(6, "ecg-view")).drawn).toBe(true);
  });

  it("rejects stale-generation data and image frames before waveform parsing or source adoption", async () => {
    const h = await waveformReady(); await waveRelay();
    send(h.realm, { kind: "stage", id: 3, decode: 2, sourceKind: 1 }); await waitReply(3, "status");
    const intent = await showMiss(h.realm, 4, 0, 2), count = waveformCalls.filter(c => c === "parse").length;
    sendPort(h.port, { kind: "waveform", id: 2 * intent + 1, frame: 0, decodeGeneration: 1, buffer: new ArrayBuffer(0) });
    sendPort(h.port, frameMessage(0)); sendPort(h.port, factsMessage(2 * intent + 1, 0, FACTS, 2));
    send(h.realm, { kind: "status", id: 5 }); await waitReply(5, "status");
    expect(waveformCalls.filter(c => c === "parse")).toHaveLength(count); expect(h.fixture.commits).toHaveLength(0);
    sendPort(h.port, { kind: "waveform", id: 2 * intent + 1, frame: 0, decodeGeneration: 2, buffer: waveformWire() }); expect((await waveRelay(4)).generation).toBe(2);
  });

  it("ignores later malformed and valid duplicates without replacing its valid retained source", async () => {
    const h = await waveformReady(), relay = await waveRelay(); const count = waveformCalls.length;
    sendPort(h.port, { kind: "waveform", decodeGeneration: 1 });
    sendPort(h.port, { kind: "waveform", id: 99, frame: 0, decodeGeneration: 1, buffer: waveformWire([99]) });
    send(h.realm, ecgBatch(3, relay, { readout: { x: 0, y: 100 } }));
    expect((await waitReply(3, "ecg-view")).readout).toEqual({ channel: 0, timeSeconds: 0, value: 0.5, unit: "mV" });
    expect(waveformCalls.slice(count).filter(c => c === "parse")).toHaveLength(0); expect(selfPosts.some(e => e.message.kind === "source-refused")).toBe(false);
  });

  it("terminates sole malformed data with exact source-qualified failure and requires restage", async () => {
    const h = await waveformReady({ wire: new ArrayBuffer(8) });
    const failure = await until(() => selfPosts.find(e => e.message.kind === "source-refused")?.message, "source refusal");
    expect(failure).toEqual({ kind: "source-refused", generation: 1, decodeGeneration: 1, code: "waveform-record" });
    expect(failure).not.toHaveProperty("id"); expect(failure).not.toHaveProperty("intent");
    sendPort(h.port, { kind: "waveform", id: 7, frame: 0, decodeGeneration: 1, buffer: waveformWire() });
    send(h.realm, { kind: "show", id: 3, frame: 0, generation: 1 }); await waitRefusal("waveform-record", 3);
    send(h.realm, { kind: "stage", id: 4, decode: 2, sourceKind: 1 }); await waitReply(4, "status");
    const intent = await showMiss(h.realm, 5, 0, 2);
    sendPort(h.port, { kind: "waveform", id: 2 * intent + 1, frame: 0, decodeGeneration: 2, buffer: waveformWire() }); expect((await waveRelay(5)).decodeGeneration).toBe(2);
  });

  it("requires actual remote parseCount and usable device extent before ready metadata", async () => {
    for (const options of [{ wire: waveformWire(undefined, { parseCount: null }) }, { invalidExtent: true }]) {
      await waveformReady(options);
      expect(await until(() => selfPosts.find(e => e.message.kind === "source-refused")?.message, "source refusal")).toMatchObject({ code: "waveform-record" });
      expect(selfPosts.some(e => e.message.kind === "waveform")).toBe(false);
    }
  });

  it("validates the entire view/points before mutation and permits a valid retry, including sparse visibility", async () => {
    const h = await waveformReady(), relay = await waveRelay(), original = relay.view as Record<string, unknown>;
    for (const [index, change] of [{ timeSpan: 0 }, { visible: new Array(2) }, { visible: [true] }, { lineWidth: 0 }, { showGrid: "yes" }].entries()) {
      send(h.realm, ecgBatch(10 + index, relay, { view: { ...original, ...change } })); await waitRefusal("InvalidValue", 10 + index);
    }
    send(h.realm, ecgBatch(20, relay, { readout: { x: NaN, y: 0 } })); await waitRefusal("InvalidValue", 20);
    expect(h.drawing.fills).not.toHaveBeenCalled(); send(h.realm, ecgBatch(21, relay)); expect((await waitReply(21, "ecg-view")).drawn).toBe(true);
  });

  it("uses real shared point and start-lane caliper helpers with literal 1s and2mV, raw units and null samples", async () => {
    const values = new Array<number>(501).fill(-1.5); values[0] = 0.5;
    const h = await waveformReady({ wire: waveformWire(values) }), relay = await waveRelay();
    send(h.realm, ecgBatch(3, relay, { readout: { x: 0, y: 100 }, caliper: { p0: { x: 0, y: 100 }, p1: { x: 800 * 500 / 501, y: 500 } } }));
    const reply = await waitReply(3, "ecg-view");
    expect(reply.readout).toEqual({ channel: 0, timeSeconds: 0, value: 0.5, unit: "mV" });
    expect(reply.caliper).toEqual({ channel: 0, deltaSeconds: 1, deltaValue: 2, unit: "mV" });
    send(h.realm, ecgBatch(4, relay, { readout: { x: 0, y: 500 } })); expect((await waitReply(4, "ecg-view")).readout).toEqual({ channel: 1, timeSeconds: 0, value: 7, unit: "" });
    const padded = await waveformReady({ wire: waveformWire([NaN, 1], { padding: true }) }), paddedRelay = await waveRelay();
    send(padded.realm, ecgBatch(3, paddedRelay, { readout: { x: 0, y: 100 }, caliper: { p0: { x: 0, y: 100 }, p1: { x: 400, y: 500 } } }));
    const missing = await waitReply(3, "ecg-view"); expect(missing.readout).toBeNull(); expect(missing.caliper).toBeNull();
  });

  it("never claims a no-touch false first draw and retires the refused record", async () => {
    const h = await waveformReady({ wire: waveformWire(undefined, { frequency: 1e308 }) }), relay = await waveRelay();
    send(h.realm, ecgBatch(3, relay)); await waitRefusal("waveform-record", 3);
    expect(h.drawing.fills).not.toHaveBeenCalled(); expect(selfPosts.some(e => e.message.kind === "ecg-view" && e.message.ok === true)).toBe(false);
    send(h.realm, ecgBatch(4, relay)); await waitRefusal("InvalidValue", 4); expect(waveformCalls.filter(c => c === "preflight")).toHaveLength(1); expect(waveformCalls.filter(c => c === "draw")).toHaveLength(0);
  });

  it("refuses image commands and Settle before waveform data, then resumes the existing image route after replacement", async () => {
    const h = await waveformReady(), relay = await waveRelay();
    send(h.realm, { kind: "commands", id: 3, generation: 1, intent: h.intent, buffer: packedBuffer({ kind: "Scroll", step: 1 }) }); await waitRefusal("InvalidValue", 3);
    send(h.realm, { kind: "settle", id: 4, frame: 0, intent: h.intent }); await waitRefusal("InvalidValue", 4);
    send(h.realm, ecgBatch(5, relay)); await waitReply(5, "ecg-view");
    expect(h.fixture.calls.some(c => c.startsWith("apply_commands") || c.startsWith("publishCpu"))).toBe(false);
    send(h.realm, { kind: "stage", id: 6, decode: 2, sourceKind: 0 }); await waitReply(6, "status");
    const image = await deliverFrame(h.realm, h.port, 7, 0, 2, FACTS, 2); await armFrame(h.realm, image, 8);
    send(h.realm, { kind: "settle", id: 9, frame: 0, intent: image.intent }); await waitReply(9, "status"); expect(h.fixture.calls).toContain("publishCpuCanvas");
  });
});

describe("waveform renderer ownership edges", () => {
  it.each([0, 2])("retains source acquisition correlation%s without a live miss and publishes only a future own show", async (correlation) => {
    const fixture = makeGlue(), drawing = recordingWaveContext(), realm = await boot(fixture.glue), port = makePort(), canvas = new OffscreenCanvas(800,600);
    Object.defineProperty(canvas, "getContext", { value: () => drawing.context }); live[live.length - 1]!.ports.push(port);
    send(realm, stageMessage({ canvas, port, sourceKind: 1 })); await waitReply(1, "status");
    sendPort(port, { kind: "waveform", id: correlation, frame: 0, decodeGeneration: 1, buffer: waveformWire() });
    send(realm, { kind: "status", id: 2 }); expect(await waitReply(2, "status")).toMatchObject({ staged: true, frames: 1 });
    expect(selfPosts.some(e => e.message.kind === "waveform")).toBe(false); expect(drawing.fills).not.toHaveBeenCalled();
    send(realm, { kind: "show", id: 3, frame: 0, generation: 1 }); const ready = await waveRelay(3);
    expect(ready.intent).toBe(2); expect(waveformCalls.filter(c => c === "parse")).toHaveLength(1);
  });

  it("retires source data on release and ignores its late port packet without parsing", async () => {
    const h = await waveformReady(), relay = await waveRelay();
    send(h.realm, { kind: "release", id: 3, generation: 1 }); await waitReply(3, "status");
    const before = waveformCalls.slice();
    sendPort(h.port, { kind: "waveform", id: 9, frame: 0, decodeGeneration: 1, buffer: waveformWire() });
    send(h.realm, ecgBatch(4, relay)); await waitRefusal("InvalidValue", 4); expect(waveformCalls).toEqual(before);
    expect(h.fixture.calls.some(c => c.startsWith("publishCpu") || c.startsWith("release_series"))).toBe(false);
  });

  it("requires native source kind at activation and rejects wrong-generation, wrong-frame or old-intent views before drawing", async () => {
    const fixture = makeGlue(), realm = await boot(fixture.glue);
    send(realm, stageMessage({ sourceKind: undefined })); await waitRefusal("InvalidValue", 1); expect(fixture.inits()).toBe(0);
    const h = await waveformReady(), relay = await waveRelay();
    for (const [index, change] of [{ generation: 0 }, { frame: 1 }, { intent: 0 }].entries()) {
      send(h.realm, ecgBatch(10 + index, relay, change)); await waitRefusal("InvalidValue", 10 + index);
    }
    expect(h.drawing.fills).not.toHaveBeenCalled(); send(h.realm, ecgBatch(20, relay)); expect((await waitReply(20, "ecg-view")).drawn).toBe(true);
  });

  it("retires the canvas cohort after a context-thrown draw and accepts no later native work", async () => {
    const h = await waveformReady(), relay = await waveRelay(); h.drawing.fills.mockImplementationOnce(() => { throw new Error("synthetic context refusal"); });
    send(h.realm, ecgBatch(3, relay));
    expect(await until(() => selfPosts.find(e => e.message.kind === "canvas-fault")?.message, "canvas failure")).toEqual({kind:"canvas-fault",code:"waveform-record"});
    const calls=h.fixture.calls.slice(),paints=h.drawing.fills.mock.calls.length;
    send(h.realm, ecgBatch(4, relay));
    send(h.realm, { kind: "resize", id: 5, generation: 1, intent: h.intent, frame: 0, width: 400, height: 300, dpr: 2, view: relay.view });
    await realSleep(5);
    expect(h.fixture.calls).toEqual(calls);expect(h.drawing.fills.mock.calls.length).toBe(paints);
    expect(selfPosts.some(e=>e.message.id===4 || e.message.id===5)).toBe(false);
  });
});

describe("waveform renderer admission boundaries", () => {
  it("suppresses every image selection and publisher while waveform stage owns even before its data arrives", async () => {
    const fixture = makeGlue(), realm = await boot(fixture.glue), port = makePort(); live[live.length - 1]!.ports.push(port);
    send(realm, stageMessage({ port, sourceKind: 1 })); const stage = await waitReply(1, "status");
    send(realm, { kind: "commands", id: 2, generation: 1, intent: stage.intent, buffer: packedBuffer({ kind: "Scroll", step: 1 }) }); await waitRefusal("InvalidValue", 2);
    send(realm, { kind: "settle", id: 3, frame: 0, intent: stage.intent }); await waitRefusal("InvalidValue", 3);
    sendPort(port, frameMessage(0)); sendPort(port, factsMessage(3, 0));
    await showMiss(realm, 4, 0, 1);
    expect(fixture.calls.some(c => c.startsWith("apply_commands") || c.startsWith("publishCpu") || c.startsWith("configure_stack") || c.startsWith("commit_cached"))).toBe(false);
    expect(waveformCalls).toEqual([]);
  });

  it("keeps metadata view snapshots stable and excludes extent fields from view commands and ACKs", async () => {
    const h = await waveformReady(), relay = await waveRelay();
    const original = relay.view as { visible: boolean[]; amplitudeScale: number };
    send(h.realm, ecgBatch(3, relay, { view: { ...original, visible: [false, true], amplitudeScale: 2 } })); await waitReply(3, "ecg-view");
    expect(original.visible).toEqual([true, true]); expect(original.amplitudeScale).toBe(1);
    send(h.realm, ecgBatch(4, relay, { deviceWidth: 3 })); await waitRefusal("UnknownOption", 4);
    send(h.realm, { kind: "show", id: 5, generation: 1, frame: 0 }); const next = await waveRelay(5);
    expect(next.view).toMatchObject({ visible: [false, true], amplitudeScale: 2 });
    expect(h.fixture.calls.filter(c => c.startsWith("bindCpuCanvas"))).toHaveLength(1);
  });

  it("checks both current generations for source-qualified malformed-data faults", async () => {
    const h = await waveformReady(); await waveRelay();
    send(h.realm, { kind: "stage", id: 3, decode: 7, sourceKind: 1 }); await waitReply(3, "status");
    await showMiss(h.realm, 4, 0, 2);
    sendPort(h.port, { kind: "waveform", id: 11, frame: 0, decodeGeneration: 1, buffer: new ArrayBuffer(8) });
    sendPort(h.port, { kind: "waveform", id: 13, frame: 0, decodeGeneration: 7, buffer: new ArrayBuffer(8) });
    const fault = await until(() => selfPosts.find(e => e.message.kind === "source-refused")?.message, "current source refusal");
    expect(fault).toEqual({ kind: "source-refused", generation: 2, decodeGeneration: 7, code: "waveform-record" });
    expect(selfPosts.filter(e => e.message.kind === "source-refused")).toHaveLength(1);
  });
});


describe("waveform canvas cohort fault boundary",()=>{
  it("quiesces the actual ecg-view context-failure path as a canvas fault rather than a source status",async()=>{
    const h=await waveformReady(),relay=await waveRelay();
    h.drawing.fills.mockImplementationOnce(()=>{throw new Error("synthetic context failure");});
    send(h.realm,ecgBatch(3,relay));
    const result=await until(()=>selfPosts.find(e=>e.message.kind==="canvas-fault" || (e.message.kind==="status" && e.message.id===3))?.message,"context outcome");
    expect(result).toEqual({kind:"canvas-fault",code:"waveform-record"});
  });
});


function resizeBatch(id:number,relay:Record<string,unknown>,extra:Record<string,unknown>={}) {
  return {kind:"resize",id,generation:relay.generation,intent:relay.intent,frame:0,width:500,height:350,dpr:2,view:relay.view,...extra};
}
async function drawnWaveform() {
  const h=await waveformReady(),relay=await waveRelay();send(h.realm,ecgBatch(3,relay));await waitReply(3,"ecg-view");
  return {...h,relay};
}
function installResizeNative(h:Awaited<ReturnType<typeof waveformReady>>) {
  const state:{future:[number,number];previewError:Error|null;mutation:"ok"|"partial"|"throw"|"mismatch";assignments:Array<[string,number]>}={future:[1000,700],previewError:null,mutation:"ok",assignments:[]};
  let width=h.canvas.width,height=h.canvas.height;
  Object.defineProperties(h.canvas,{
    width:{get:()=>width,set:(value:number)=>{width=value;state.assignments.push(["width",value]);}},
    height:{get:()=>height,set:(value:number)=>{height=value;state.assignments.push(["height",value]);}},
  });
  h.fixture.glue.previewCpuCanvasResize=(cssWidth:number,cssHeight:number,dpr:number)=>{
    h.fixture.calls.push(`previewCpuCanvasResize:${cssWidth}:${cssHeight}:${dpr}`);
    if(state.previewError)throw state.previewError;
    const record=new DataView(h.fixture.backing,256,8);record.setUint32(0,state.future[0],true);record.setUint32(4,state.future[1],true);return 256;
  };
  h.fixture.glue.resizeCpuCanvas=(cssWidth:number,cssHeight:number,dpr:number)=>{
    h.fixture.calls.push(`resizeCpuCanvas:${cssWidth}:${cssHeight}:${dpr}`);
    if(state.mutation==="throw")throw new Error("synthetic native resize refusal");
    if(h.canvas.width!==state.future[0] || h.canvas.height!==state.future[1]){
      h.canvas.width=state.future[0]+(state.mutation==="mismatch" ? 1 : 0);
      if(state.mutation==="partial")throw new Error("synthetic partial native mutation");
      h.canvas.height=state.future[1];
    }
  };
  return state;
}

describe("owned waveform resize renderer",()=>{
  it("uses actual native future extent, shared preflight and one retained-record draw before exact success",async()=>{
    const h=await drawnWaveform(),native=installResizeNative(h),before=waveformCalls.filter(c=>c==="draw").length;
    send(h.realm,resizeBatch(4,h.relay,{view:{...(h.relay.view as object),amplitudeScale:2}}));
    expect(await waitReply(4,"resize")).toEqual({kind:"resize",id:4,ok:true,generation:1,intent:h.intent,frame:0,deviceWidth:1000,deviceHeight:700,drawn:true});
    expect(native.assignments).toEqual([["width",1000],["height",700]]);
    expect(waveformCalls.filter(c=>c==="draw")).toHaveLength(before+1);
    expect(waveformCalls.filter(c=>c==="parse")).toHaveLength(1);expect(waveformCalls.filter(c=>c==="prepare")).toHaveLength(1);
    const preview=h.fixture.calls.findIndex(c=>c.startsWith("previewCpuCanvasResize:")),resize=h.fixture.calls.findIndex(c=>c.startsWith("resizeCpuCanvas:"));
    expect(preview).toBeGreaterThan(-1);expect(resize).toBeGreaterThan(preview);
    send(h.realm,{kind:"show",id:5,generation:1,frame:0});expect((await waveRelay(5)).view).toMatchObject({amplitudeScale:2});
    expect(h.fixture.calls.some(c=>c.startsWith("publishCpu") || c.startsWith("configure_stack"))).toBe(false);
  });

  it("does not assign dimensions or redraw unchanged extent/view, but records native CSS/DPR bookkeeping",async()=>{
    const h=await drawnWaveform(),native=installResizeNative(h);native.future=[800,600];
    const before=waveformCalls.filter(c=>c==="draw").length,fills=h.drawing.fills.mock.calls.length;
    send(h.realm,resizeBatch(4,h.relay,{width:200,height:150,dpr:4}));
    expect(await waitReply(4,"resize")).toEqual({kind:"resize",id:4,ok:true,generation:1,intent:h.intent,frame:0,deviceWidth:800,deviceHeight:600,drawn:false});
    expect(native.assignments).toEqual([]);expect(h.drawing.fills.mock.calls.length).toBe(fills);expect(waveformCalls.filter(c=>c==="draw")).toHaveLength(before);
    expect(h.fixture.calls).toContain("resizeCpuCanvas:200:150:4");
    send(h.realm,resizeBatch(5,h.relay,{view:{...(h.relay.view as object),lineWidth:2}}));
    expect(await waitReply(5,"resize")).toMatchObject({ok:true,drawn:true});
    expect(native.assignments).toEqual([]);expect(waveformCalls.filter(c=>c==="draw")).toHaveLength(before+1);
  });

  it("refuses unusable derived geometry before native resize and preserves accepted view for a valid retry",async()=>{
    const h=await drawnWaveform(),native=installResizeNative(h),fills=h.drawing.fills.mock.calls.length;
    send(h.realm,resizeBatch(4,h.relay,{view:{...(h.relay.view as object),timeSpan:Number.MIN_VALUE}}));
    expect(await waitReply(4,"resize")).toEqual({kind:"resize",id:4,ok:false,code:"waveform-record",generation:1,intent:h.intent,frame:0,deviceWidth:800,deviceHeight:600,view:h.relay.view});
    expect(native.assignments).toEqual([]);expect(h.fixture.calls.some(c=>c.startsWith("resizeCpuCanvas:"))).toBe(false);expect(h.drawing.fills.mock.calls.length).toBe(fills);
    send(h.realm,resizeBatch(5,h.relay));expect(await waitReply(5,"resize")).toMatchObject({ok:true,deviceWidth:1000,deviceHeight:700});
    expect(waveformCalls.filter(c=>c==="parse")).toHaveLength(1);
  });

  it("keeps structural candidate and native byte-overflow refusals ordinary and permits later valid resize",async()=>{
    const h=await drawnWaveform(),native=installResizeNative(h);
    send(h.realm,resizeBatch(4,h.relay,{view:{...(h.relay.view as object),visible:[true]}}));
    expect(await waitReply(4,"resize")).toMatchObject({ok:false,code:"waveform-record",view:h.relay.view});
    expect(h.fixture.calls.some(c=>c.startsWith("previewCpuCanvasResize:"))).toBe(false);
    native.previewError=new Error("synthetic checked byte overflow");send(h.realm,resizeBatch(5,h.relay,{width:Number.MAX_VALUE,height:Number.MAX_VALUE}));
    expect(await waitReply(5,"resize")).toMatchObject({ok:false,view:h.relay.view,deviceWidth:800,deviceHeight:600});expect(native.assignments).toEqual([]);
    native.previewError=null;send(h.realm,resizeBatch(6,h.relay));expect(await waitReply(6,"resize")).toMatchObject({ok:true});
  });

  it("requires an actual successful draw for THIS show, not metadata or a previous show",async()=>{
    const h=await waveformReady(),relay=await waveRelay();installResizeNative(h);
    send(h.realm,resizeBatch(3,relay));await waitRefusal("InvalidValue",3);expect(h.fixture.calls.some(c=>c.startsWith("previewCpuCanvasResize:"))).toBe(false);
    send(h.realm,ecgBatch(4,relay));await waitReply(4,"ecg-view");
    send(h.realm,{kind:"show",id:5,generation:1,frame:0});const next=await waveRelay(5);
    send(h.realm,resizeBatch(6,next));await waitRefusal("InvalidValue",6);
    send(h.realm,resizeBatch(7,relay));await waitRefusal("InvalidValue",7);
    expect(h.fixture.calls.some(c=>c.startsWith("previewCpuCanvasResize:"))).toBe(false);
    send(h.realm,ecgBatch(8,next));await waitReply(8,"ecg-view");send(h.realm,resizeBatch(9,next));expect(await waitReply(9,"resize")).toMatchObject({ok:true});
  });

  it("refuses stale or malformed envelopes before native or accepted-state reply, then honors current release",async()=>{
    const h=await drawnWaveform();installResizeNative(h);
    const missing:Record<string,unknown>=resizeBatch(4,h.relay);delete missing.view;
    for(const [index,wrong]of[{generation:0},{intent:h.intent-1},{frame:1},{width:0},{dpr:0},{extra:true}].entries()){
      const id=10+index;send(h.realm,resizeBatch(id,h.relay,wrong));await waitRefusal("extra"in wrong ? "UnknownOption" : "InvalidValue",id);
    }
    send(h.realm,missing);await waitRefusal("InvalidValue",4);
    expect(h.fixture.calls.some(c=>c.startsWith("previewCpuCanvasResize:"))).toBe(false);
    expect(selfPosts.some(e=>e.message.kind==="resize")).toBe(false);
    send(h.realm,{kind:"release",id:20,generation:1});await waitReply(20,"status");
    send(h.realm,resizeBatch(21,h.relay));await waitRefusal("InvalidValue",21);
  });

  it.each(["partial","throw","mismatch"] as const)("quiesces the whole cohort on native mutation failure %s including a queued newer source",async mutation=>{
    const h=await drawnWaveform(),native=installResizeNative(h);native.mutation=mutation;
    send(h.realm,resizeBatch(4,h.relay));send(h.realm,{kind:"stage",id:5,decode:2,sourceKind:1});
    expect(await until(()=>selfPosts.find(e=>e.message.kind==="canvas-fault")?.message,"canvas fault")).toEqual({kind:"canvas-fault",code:"waveform-record"});
    const calls=h.fixture.calls.slice(),moduleCalls=waveformCalls.slice(),posts=selfPosts.length;
    send(h.realm,ecgBatch(6,h.relay));send(h.realm,{kind:"release",id:7,generation:1});send(h.realm,{kind:"status",id:8});
    sendPort(h.port,{kind:"waveform",id:9,frame:0,decodeGeneration:2,buffer:waveformWire()});await realSleep(5);
    expect(h.fixture.calls).toEqual(calls);expect(waveformCalls).toEqual(moduleCalls);expect(selfPosts).toHaveLength(posts);
    expect(selfPosts.some(e=>e.message.kind==="trap" || (e.message.id===4&&e.message.ok===true) || e.message.id===5)).toBe(false);
    if(mutation==="partial")expect(native.assignments).toEqual([["width",1000]]);
  });

  it("treats a post-background context throw after resize as a cohort fault with no successful draw",async()=>{
    const h=await drawnWaveform();installResizeNative(h);const before=h.drawing.fills.mock.calls.length;
    h.drawing.strokes.mockImplementationOnce(()=>{throw new Error("synthetic post-fill context failure");});
    send(h.realm,resizeBatch(4,h.relay));expect(await until(()=>selfPosts.find(e=>e.message.kind==="canvas-fault")?.message,"paint fault")).toEqual({kind:"canvas-fault",code:"waveform-record"});
    expect(h.drawing.fills.mock.calls.length).toBeGreaterThan(before);expect(selfPosts.some(e=>e.message.id===4&&e.message.ok===true)).toBe(false);
  });

  it("keeps a mocked native RuntimeError on the existing Rust-trap path rather than canvas-fault",async()=>{
    const h=await drawnWaveform(),native=installResizeNative(h);native.previewError=new WebAssembly.RuntimeError("synthetic preview trap");
    send(h.realm,resizeBatch(4,h.relay));await waitTrap(1);expect(selfPosts.some(e=>e.message.kind==="canvas-fault"||e.message.kind==="resize")).toBe(false);
    const calls=h.fixture.calls.slice();send(h.realm,{kind:"release",id:5,generation:1});await realSleep(5);expect(h.fixture.calls).toEqual(calls);
  });
});

describe("waveform resize physical FIFO across sources",()=>{
  it("finishes the captured physical resize before a queued replacement and rejects old-source resize authority",async()=>{
    const h=await drawnWaveform(),native=installResizeNative(h);
    send(h.realm,resizeBatch(4,h.relay));send(h.realm,{kind:"stage",id:5,decode:2,sourceKind:1});
    expect(await waitReply(4,"resize")).toMatchObject({ok:true,generation:1,intent:h.intent,deviceWidth:1000,deviceHeight:700});
    expect(await waitReply(5,"status")).toMatchObject({ok:true,generation:2,staged:true});
    send(h.realm,resizeBatch(6,h.relay));await waitRefusal("InvalidValue",6);
    expect(h.fixture.calls.filter(c=>c.startsWith("previewCpuCanvasResize:"))).toHaveLength(1);
    const next=await showMiss(h.realm,7,0,2);
    sendPort(h.port,{kind:"waveform",id:2*next+1,frame:0,decodeGeneration:2,buffer:waveformWire()});
    const relay=await waveRelay(7);expect(relay).toMatchObject({generation:2,decodeGeneration:2,deviceWidth:1000,deviceHeight:700});
    send(h.realm,ecgBatch(8,relay));await waitReply(8,"ecg-view");
    const assignments=native.assignments.slice();send(h.realm,resizeBatch(9,relay));
    expect(await waitReply(9,"resize")).toMatchObject({ok:true,generation:2,drawn:false});
    expect(native.assignments).toEqual(assignments);expect(h.fixture.calls.filter(c=>c.startsWith("bindCpuCanvas:"))).toHaveLength(1);
    expect(waveformCalls.filter(c=>c==="parse")).toHaveLength(2);
  });
});

describe("future extent geometry admission",()=>{
  it("refuses future-only numeric overflow before resize while the same accepted view draws at the old extent",async()=>{
    const h=await drawnWaveform(),native=installResizeNative(h);
    // At old800px,800/5e-306 is finite1.6e308. At future1000px the
    // factor exceeds Number.MAX_VALUE, so the SAME shared planner refuses.
    const tiny={...(h.relay.view as object),timeSpan:5e-306};
    send(h.realm,ecgBatch(4,h.relay,{view:tiny}));expect(await waitReply(4,"ecg-view")).toMatchObject({drawn:true});
    const fills=h.drawing.fills.mock.calls.length;
    send(h.realm,resizeBatch(5,h.relay,{view:tiny}));
    expect(await waitReply(5,"resize")).toMatchObject({ok:false,deviceWidth:800,deviceHeight:600,view:tiny});
    expect(native.assignments).toEqual([]);expect(h.fixture.calls.some(c=>c.startsWith("resizeCpuCanvas:"))).toBe(false);expect(h.drawing.fills.mock.calls.length).toBe(fills);
    send(h.realm,resizeBatch(6,h.relay));expect(await waitReply(6,"resize")).toMatchObject({ok:true,deviceWidth:1000,deviceHeight:700});
  });
});

describe("the render worker's interpolation trial", () => {
  it("applies a mode-only batch through the setter and publishes once", async () => {
    const fixture = makeGlue();
    const { realm, port, generation } = await bootReady(fixture);
    const relay = await deliverFrame(realm, port, 2, 0, generation);
    await armFrame(realm, relay, 3, 0);
    send(realm, { kind: "settle", id: 4, frame: 0, intent: relay.intent });
    expect(await waitReply(4, "status")).toMatchObject({ ok: true, published: 0 });
    // The settle published the kind-0 frame through the mono export.
    expect(fixture.calls.filter((x) => x.startsWith("publishCpu"))).toEqual([
      "publishCpuCanvas",
    ]);
    // The mode-only batch carries the empty command buffer the packer
    // accepts, with both fields present beside it.
    send(realm, {
      kind: "commands",
      id: 5,
      generation,
      intent: relay.intent,
      interpolation: 1,
      interpolationGeneration: 7,
      buffer: packedBuffer(),
    });
    expect(await waitReply(5, "status")).toMatchObject({ ok: true });
    expect(fixture.calls).toContain("setCpuInterpolation:1");
    // The kind-0 frame publishes through the mono export, never the colour
    // one: the route the publication's facts kind selects, pinned by name.
    expect(fixture.calls.filter((x) => x.startsWith("publishCpu"))).toEqual([
      "publishCpuCanvas",
      "publishCpuCanvas",
    ]);
  });

  it("publishes a colour source's trial through publishCpuColor(1) by name", async () => {
    const fixture = makeGlue();
    const { realm, port, generation } = await bootReady(fixture);
    const relay = await deliverFrame(
      realm,
      port,
      2,
      0,
      generation,
      { ...FACTS, kind: 1, sampleLen: 48 },
      1,
      colourSampleBytes(),
    );
    await armFrame(realm, relay, 3, 0);
    send(realm, { kind: "settle", id: 4, frame: 0, intent: relay.intent });
    expect(await waitReply(4, "status")).toMatchObject({ ok: true, published: 0 });
    // The settle published the kind-1 frame through the colour export.
    expect(fixture.calls.filter((x) => x.startsWith("publishCpu"))).toEqual([
      "publishCpuColor:1",
    ]);
    send(realm, {
      kind: "commands",
      id: 5,
      generation,
      intent: relay.intent,
      interpolation: 1,
      interpolationGeneration: 7,
      buffer: packedBuffer(),
    });
    expect(await waitReply(5, "status")).toMatchObject({ ok: true });
    expect(fixture.calls).toContain("setCpuInterpolation:1");
    // The kind-1 trial's publish routes through the colour export too,
    // pinned by name: a trial that blitted the owned canvas through
    // publishCpuCanvas would show that name here instead.
    expect(fixture.calls.filter((x) => x.startsWith("publishCpu"))).toEqual([
      "publishCpuColor:1",
      "publishCpuColor:1",
    ]);
  });

  it("commits a mode-only trial before any publication without publishing", async () => {
    const fixture = makeGlue();
    const { realm, generation, intent } = await bootReady(fixture);
    send(realm, {
      kind: "commands",
      id: 2,
      generation,
      intent,
      interpolation: 1,
      interpolationGeneration: 3,
      buffer: packedBuffer(),
    });
    expect(await waitReply(2, "status")).toMatchObject({ ok: true });
    expect(fixture.calls).toContain("setCpuInterpolation:1");
    expect(fixture.calls.some((x) => x.startsWith("publishCpu"))).toBe(false);
  });

  it("refuses interpolation fields that are incomplete or out of range before any export", async () => {
    const fixture = makeGlue();
    const { realm, generation, intent } = await bootReady(fixture);
    const before = fixture.calls.length;
    send(realm, {
      kind: "commands", id: 2, generation, intent, interpolation: 1, buffer: packedBuffer(),
    });
    expect(await waitRefusal("InvalidValue", 2)).toMatchObject({ id: 2 });
    send(realm, {
      kind: "commands", id: 3, generation, intent, interpolationGeneration: 7, buffer: packedBuffer(),
    });
    expect(await waitRefusal("InvalidValue", 3)).toMatchObject({ id: 3 });
    send(realm, {
      kind: "commands", id: 4, generation, intent, interpolation: 2, interpolationGeneration: 7,
      buffer: packedBuffer(),
    });
    expect(await waitRefusal("InvalidValue", 4)).toMatchObject({ id: 4 });
    send(realm, {
      kind: "commands", id: 5, generation, intent, interpolation: 1, interpolationGeneration: 1.5,
      buffer: packedBuffer(),
    });
    expect(await waitRefusal("InvalidValue", 5)).toMatchObject({ id: 5 });
    send(realm, {
      kind: "commands", id: 6, generation, intent, interpolation: 1, interpolationGeneration: -1,
      buffer: packedBuffer(),
    });
    expect(await waitRefusal("InvalidValue", 6)).toMatchObject({ id: 6 });
    expect(fixture.calls.slice(before)).toEqual([]);
  });

  it("keeps a blit-failed trial unsettled and names no previous mode", async () => {
    const fixture = makeGlue({ failPublishAt: 2, publishError: "canvas blit failed" });
    const { realm, port, generation } = await bootReady(fixture);
    const relay = await deliverFrame(realm, port, 2, 0, generation);
    await armFrame(realm, relay, 3, 0);
    // The settle is the first publish and succeeds.
    send(realm, { kind: "settle", id: 4, frame: 0, intent: relay.intent });
    expect(await waitReply(4, "status")).toMatchObject({ ok: true, published: 0 });
    // The mode batch's publish is the second and fails the blit.
    send(realm, {
      kind: "commands",
      id: 5,
      generation,
      intent: relay.intent,
      interpolation: 1,
      interpolationGeneration: 7,
      buffer: packedBuffer(),
    });
    const refusal = await waitRefusal("decode", 5);
    expect(refusal).toMatchObject({ interpolationGeneration: 7, generation });
    expect(refusal.previousInterpolation).toBeUndefined();
    // The trial stays unsettled: no restore call ever ran.
    expect(fixture.calls).toContain("setCpuInterpolation:1");
    expect(fixture.calls).not.toContain("setCpuInterpolation:0");
    // The retry of the same trial succeeds and commits it.
    send(realm, {
      kind: "commands",
      id: 6,
      generation,
      intent: relay.intent,
      interpolation: 1,
      interpolationGeneration: 7,
      buffer: packedBuffer(),
    });
    expect(await waitReply(6, "status")).toMatchObject({ ok: true });
    expect(fixture.calls.filter((x) => x === "setCpuInterpolation:1")).toHaveLength(2);
  });

  it("commits a pending trial when an ordinary settle publishes, and the later terminal refusal names it", async () => {
    // Publish call ordinals: the settle is 1, the trial's publish is 2, the
    // re-armed settle is 3, the next trial's publish is 4.
    const fixture = makeGlue({
      failPublishWhen: (call) =>
        call === 2
          ? "canvas blit failed"
          : call === 4
            ? "cpu raster extent is outside the pre-sized canvas"
            : undefined,
    });
    const { realm, port, generation } = await bootReady(fixture);
    const relay = await deliverFrame(realm, port, 2, 0, generation);
    await armFrame(realm, relay, 3, 0);
    send(realm, { kind: "settle", id: 4, frame: 0, intent: relay.intent });
    expect(await waitReply(4, "status")).toMatchObject({ ok: true, published: 0 });
    // The mode batch's publish is the second and fails the blit, leaving
    // the trial pending with the raster holding Linear.
    send(realm, {
      kind: "commands",
      id: 5,
      generation: 1,
      intent: relay.intent,
      interpolation: 1,
      interpolationGeneration: 7,
      buffer: packedBuffer(),
    });
    const refusal = await waitRefusal("decode", 5);
    expect(refusal).toMatchObject({ interpolationGeneration: 7, generation });
    expect(refusal.previousInterpolation).toBeUndefined();
    // The next successful publish is an ordinary settle, not a resent mode
    // batch. It draws the raster's trial mode, so it commits the trial as
    // the published record.
    await armFrame(realm, relay, 6, 0);
    send(realm, { kind: "settle", id: 7, frame: 0, intent: relay.intent });
    expect(await waitReply(7, "status")).toMatchObject({ ok: true, published: 0 });
    // The next trial's terminal refusal restores and reports the committed
    // mode, the one the canvas actually shows, never the pre-trial Nearest.
    send(realm, {
      kind: "commands",
      id: 8,
      generation: 1,
      intent: relay.intent,
      interpolation: 0,
      interpolationGeneration: 9,
      buffer: packedBuffer(),
    });
    const terminal = await waitRefusal("decode", 8);
    expect(terminal).toMatchObject({
      interpolationGeneration: 9,
      generation,
      previousInterpolation: 1,
    });
    // The restore went to the committed trial mode: the setter ran with 1
    // for the first trial and again for the restore.
    expect(fixture.calls.filter((x) => x === "setCpuInterpolation:1")).toHaveLength(2);
  });

  it("cancels a raster-refused trial, restores the published mode and names it", async () => {
    const fixture = makeGlue({ failPublishAt: 2, publishError: "cpu raster generation is stale" });
    const { realm, port, generation } = await bootReady(fixture);
    const relay = await deliverFrame(realm, port, 2, 0, generation);
    await armFrame(realm, relay, 3, 0);
    send(realm, { kind: "settle", id: 4, frame: 0, intent: relay.intent });
    expect(await waitReply(4, "status")).toMatchObject({ ok: true, published: 0 });
    send(realm, {
      kind: "commands",
      id: 5,
      generation,
      intent: relay.intent,
      interpolation: 1,
      interpolationGeneration: 7,
      buffer: packedBuffer(),
    });
    const refusal = await waitRefusal("decode", 5);
    expect(refusal).toMatchObject({
      interpolationGeneration: 7,
      generation,
      previousInterpolation: 0,
    });
    // The terminal trial is cancelled: the raster is restored to the
    // published mode and the trial is never retried.
    expect(fixture.calls).toContain("setCpuInterpolation:0");
    // A mode-only batch revokes the publication's eligibility, the existing
    // rule, so the repaint re-arms it through a frame-scoped batch first.
    await armFrame(realm, relay, 6, 0);
    send(realm, { kind: "settle", id: 7, frame: 0, intent: relay.intent });
    expect(await waitReply(7, "status")).toMatchObject({ ok: true, published: 0 });
    expect(fixture.calls.filter((x) => x === "setCpuInterpolation:1")).toHaveLength(1);
  });

  it("restores the published record's mode, not the failed trial's, when an older trial fails after a newer commit", async () => {
    const fixture = makeGlue({ failPublishAt: 3, publishError: "cpu raster extent is outside the pre-sized canvas" });
    const { realm, port, generation } = await bootReady(fixture);
    const relay = await deliverFrame(realm, port, 2, 0, generation);
    await armFrame(realm, relay, 3, 0);
    send(realm, { kind: "settle", id: 4, frame: 0, intent: relay.intent });
    expect(await waitReply(4, "status")).toMatchObject({ ok: true });
    // The newer intent commits first.
    send(realm, {
      kind: "commands",
      id: 5,
      generation,
      intent: relay.intent,
      interpolation: 0,
      interpolationGeneration: 8,
      buffer: packedBuffer(),
    });
    expect(await waitReply(5, "status")).toMatchObject({ ok: true });
    // The older trial then fails terminally.
    send(realm, {
      kind: "commands",
      id: 6,
      generation,
      intent: relay.intent,
      interpolation: 1,
      interpolationGeneration: 7,
      buffer: packedBuffer(),
    });
    const refusal = await waitRefusal("decode", 6);
    expect(refusal).toMatchObject({
      interpolationGeneration: 7,
      generation,
      previousInterpolation: 0,
    });
    // The restore went to the published mode, never to the failed trial's.
    expect(fixture.calls).toContain("setCpuInterpolation:0");
    expect(fixture.calls.filter((x) => x === "setCpuInterpolation:1")).toHaveLength(1);
  });

  it("returns the raster to Nearest when a source is replaced, before the next source's first draw", async () => {
    const fixture = makeGlue();
    const { realm, port } = await bootReady(fixture);
    const relay = await deliverFrame(realm, port, 2, 0, 1);
    await armFrame(realm, relay, 3, 0);
    send(realm, { kind: "settle", id: 4, frame: 0, intent: relay.intent });
    expect(await waitReply(4, "status")).toMatchObject({ ok: true, published: 0 });
    // Series A publishes Linear and draws with it.
    send(realm, {
      kind: "commands",
      id: 5,
      generation: 1,
      intent: relay.intent,
      interpolation: 1,
      interpolationGeneration: 7,
      buffer: packedBuffer(),
    });
    expect(await waitReply(5, "status")).toMatchObject({ ok: true });
    expect(fixture.calls).toContain("setCpuInterpolation:1");
    // Series B replaces A. The plan's state table starts a new source at
    // Nearest, and the canvas binds once per spawn, so the replacement
    // itself must return the persistent raster to Nearest.
    const beforeStage = fixture.calls.length;
    send(realm, { kind: "stage", id: 6, decode: 2, sourceKind: 0 });
    expect(await waitReply(6, "status")).toMatchObject({ ok: true, generation: 2 });
    expect(fixture.calls.lastIndexOf("setCpuInterpolation:0"))
      .toBeGreaterThan(fixture.calls.lastIndexOf("setCpuInterpolation:1"));
    // Series B's first draw runs after the reset, with no Linear call
    // between the reset and it.
    const relayB = await deliverFrame(realm, port, 7, 0, 2, { ...FACTS }, 2);
    await armFrame(realm, relayB, 8, 0);
    send(realm, { kind: "settle", id: 9, frame: 0, intent: relayB.intent });
    expect(await waitReply(9, "status")).toMatchObject({ ok: true, published: 0 });
    const firstPublishOfB = fixture.calls.findIndex(
      (call, index) => index >= beforeStage && call.startsWith("publishCpu"),
    );
    expect(firstPublishOfB).toBeGreaterThan(fixture.calls.lastIndexOf("setCpuInterpolation:0"));
  });

  it("returns the raster to Nearest on release, so the next stage starts Nearest", async () => {
    const fixture = makeGlue();
    const { realm, port } = await bootReady(fixture);
    const relay = await deliverFrame(realm, port, 2, 0, 1);
    await armFrame(realm, relay, 3, 0);
    send(realm, { kind: "settle", id: 4, frame: 0, intent: relay.intent });
    expect(await waitReply(4, "status")).toMatchObject({ ok: true, published: 0 });
    send(realm, {
      kind: "commands",
      id: 5,
      generation: 1,
      intent: relay.intent,
      interpolation: 1,
      interpolationGeneration: 7,
      buffer: packedBuffer(),
    });
    expect(await waitReply(5, "status")).toMatchObject({ ok: true });
    expect(fixture.calls).toContain("setCpuInterpolation:1");
    send(realm, { kind: "release", id: 6, generation: 1 });
    expect(await waitReply(6, "status")).toMatchObject({ ok: true, staged: false });
    expect(fixture.calls.lastIndexOf("setCpuInterpolation:0"))
      .toBeGreaterThan(fixture.calls.lastIndexOf("setCpuInterpolation:1"));
  });
});

/**
 * F-247's remote half, review pass 1. The commands envelope's `mask` field,
 * the fresh frame accept's enable flag and the refused-accept notices, at
 * the worker's own protocol level. The glue's `accept_presentation_mask`
 * records every call, so the flag-only form, the fresh frame's enable
 * value and the notice tokens are read from the mock's own records, never
 * from the worker's internals.
 */
describe("the render worker's presentation mask flag", () => {
  /** A 46-byte mask wire: the 44-byte header, columns 4, rows 1, flags 1,
   * then the two-byte plane. Nothing decodes it at this level. */
  function maskWire(): ArrayBuffer {
    const buffer = new ArrayBuffer(46);
    const view = new DataView(buffer);
    view.setUint32(0, 4, true);
    view.setUint32(4, 1, true);
    view.setUint32(8, 1, true);
    return buffer;
  }

  /** A port frame message carrying the mask buffer, the decode worker's
   * masked shape. */
  function maskedFrameMessage(frame: number): Record<string, unknown> {
    return { ...frameMessage(frame), mask: maskWire() };
  }

  /** Publish `frame` through the decode route with its own mask buffer. */
  async function deliverMaskedFrame(
    realm: WorkerRealm,
    port: PortStub,
    showId: number,
    frame: number,
    generation: number,
  ): Promise<Record<string, unknown>> {
    const intent = await showMiss(realm, showId, frame, generation);
    sendPort(port, maskedFrameMessage(frame));
    sendPort(port, factsMessage(2 * intent + 1, frame));
    return waitFacts(showId, "decode");
  }

  it("applies a mask-only batch on the current publication", async () => {
    const fixture = makeGlue();
    const { realm, port, generation } = await bootReady(fixture);
    const relay = await deliverMaskedFrame(realm, port, 2, 0, generation);
    send(realm, { kind: "commands", id: 3, generation, intent: relay.intent, frame: 0,
      buffer: packedBuffer(), mask: 0 });
    expect(await waitReply(3, "status")).toMatchObject({ ok: true });
    // The flag-only form: ticket 0, no bytes, the frame the publication
    // shows, enable false. The first record is frame 0's own commit accept.
    expect(fixture.maskAccepts).toEqual([
      { ticket: expect.any(Number), len: 46, enable: true, index: 0, epoch: EPOCH, content: CONTENT },
      { ticket: 0, len: 0, enable: false, index: 0, epoch: EPOCH, content: CONTENT },
    ]);
  });

  it("refuses a mask flag that names no frame", async () => {
    const fixture = makeGlue();
    const { realm, port, generation, intent } = await bootReady(fixture);
    await deliverMaskedFrame(realm, port, 2, 0, generation);
    send(realm, { kind: "commands", id: 3, generation, intent, buffer: packedBuffer(), mask: 1 });
    expect(await waitRefusal("InvalidValue", 3)).toBeDefined();
    // The frame's own commit accept ran, but the frame-less batch answered
    // no flag-only accept.
    expect(fixture.maskAccepts.every((call) => call.ticket !== 0)).toBe(true);
  });

  it("flips the flag first and then publishes the interpolation trial once", async () => {
    const fixture = makeGlue();
    const { realm, port, generation } = await bootReady(fixture);
    const relay = await deliverMaskedFrame(realm, port, 2, 0, generation);
    send(realm, { kind: "commands", id: 3, generation, intent: relay.intent, frame: 0,
      buffer: packedBuffer(), mask: 0, interpolation: 1, interpolationGeneration: 7 });
    expect(await waitReply(3, "status")).toMatchObject({ ok: true });
    // The mask flag applies before the trial's setter and its one publish,
    // so the published draw carries the new mask state.
    const acceptAt = fixture.calls.findIndex((call) => call.startsWith("accept_presentation_mask"));
    const setterAt = fixture.calls.indexOf("setCpuInterpolation:1");
    const publishAt = fixture.calls.findIndex((call) => call.startsWith("publishCpu"));
    expect(acceptAt).toBeGreaterThanOrEqual(0);
    expect(setterAt).toBeGreaterThan(acceptAt);
    expect(publishAt).toBeGreaterThan(setterAt);
    expect(fixture.calls.filter((call) => call.startsWith("publishCpu")).length).toBe(1);
  });

  it("keeps a fresh frame's accept off after the toggle turned the flag off", async () => {
    // The review's D2: the flag-only accept on frame 0 turns the flag off,
    // then a fresh frame 1 commits. Its own mask must be accepted with
    // enable false, so the non-resident frame does not redraw the mask the
    // toggle turned off.
    const fixture = makeGlue();
    const { realm, port, generation } = await bootReady(fixture);
    const relay = await deliverMaskedFrame(realm, port, 2, 0, generation);
    send(realm, { kind: "commands", id: 3, generation, intent: relay.intent, frame: 0,
      buffer: packedBuffer(), mask: 0 });
    expect(await waitReply(3, "status")).toMatchObject({ ok: true });
    await deliverMaskedFrame(realm, port, 4, 1, generation);
    const fresh = fixture.maskAccepts.filter((call) => call.ticket !== 0);
    expect(fresh.length).toBe(2);
    // The fresh frame's mask carries the toggled-off flag, so the
    // non-resident frame does not redraw the mask the toggle turned off.
    expect(fresh.at(-1)).toMatchObject({ enable: false, index: 1 });
  });

  it("records the stage message's mask flag for a fresh frame's accept", async () => {
    // Review pass 2, D1: the page sends its own flag on the activating
    // stage, so a session whose owner pressed the toggle before Display
    // starts with the page's record. The first masked frame's own accept
    // carries enable false with no flag-only press sent first.
    const fixture = makeGlue();
    const { realm, port, generation } = await bootReady(fixture, { mask: 0 });
    await deliverMaskedFrame(realm, port, 2, 0, generation);
    const accepts = fixture.maskAccepts.filter((call) => call.ticket !== 0);
    expect(accepts).toHaveLength(1);
    expect(accepts[0]).toMatchObject({ enable: false, index: 0 });
  });

  it("rewrites a refused wire accept to refused-mask on the relayed facts", async () => {
    const fixture = makeGlue({ maskCode: 2 });
    const { realm, port, generation } = await bootReady(fixture);
    const relay = await deliverMaskedFrame(realm, port, 2, 0, generation);
    expect((relay.facts as Record<string, unknown>).presentation).toBe("refused-mask");
  });

  it("names a stale accept on the relayed facts, its own token", async () => {
    const fixture = makeGlue({ maskCode: 0 });
    const { realm, port, generation } = await bootReady(fixture);
    const relay = await deliverMaskedFrame(realm, port, 2, 0, generation);
    // The review's S4: a stale accept is not a mask refusal, so it names
    // its own token and the page gives it its own sentence.
    expect((relay.facts as Record<string, unknown>).presentation).toBe("stale-mask");
  });

  it("names a length refusal on the relayed facts, its own token", async () => {
    // Review pass 2, N4: the export answers 3 when the wire's length is
    // not the outstanding allocation's, its own code, so the page never
    // reads a length refusal as the stale accept's sentence.
    const fixture = makeGlue({ maskCode: 3 });
    const { realm, port, generation } = await bootReady(fixture);
    const relay = await deliverMaskedFrame(realm, port, 2, 0, generation);
    expect((relay.facts as Record<string, unknown>).presentation).toBe("wrong-length");
  });

  it("draws the committed frame unmasked when the accept throws, and names the refusal", async () => {
    // The review's S6: a throw from the accept after the frame commit must
    // not fail the frame. The facts relay names the refusal, the
    // publication proceeds, and the slot is released.
    const fixture = makeGlue({ maskThrow: "allocation refused" });
    const { realm, port, generation } = await bootReady(fixture);
    const relay = await deliverMaskedFrame(realm, port, 2, 0, generation);
    expect((relay.facts as Record<string, unknown>).presentation).toBe("refused-mask");
    // The frame still published: the armed presentation transaction, then
    // the settle, answer for it as any committed frame's would.
    await armFrame(realm, relay, 3, 0);
    send(realm, { kind: "settle", id: 4, frame: 0, intent: relay.intent });
    expect(await waitReply(4, "status")).toMatchObject({ ok: true, published: 0 });
    // The slot the failed accept allocated is released, never stranded.
    expect(fixture.calls.some((call) => call.startsWith("release_bulk:"))).toBe(true);
  });
});
