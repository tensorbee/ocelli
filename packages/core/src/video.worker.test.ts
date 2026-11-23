/**
 * The production video worker's open path against the native result
 * schema, in this realm.
 *
 * The actual worker module is imported for its side effects: it binds
 * `self.onmessage` in this stubbed realm, exactly as a real worker realm
 * binds it. The module URL names a mocked glue namespace owned by this
 * test, and the mocked `video_open_input` resolves the literal actual
 * native-shaped JSON bytes, the exact object `VideoOutcome::to_json`
 * writes. The legacy global exports (`video_error`, `video_error_code`,
 * `video_metadata`) throw, so an accepted or refused result can only
 * travel through the operation-local path. Fake source replies do not
 * discharge this composition.
 */

/// <reference lib="webworker" />

import { beforeEach, describe, expect, it, vi } from "vitest";

import { packCommands } from "./commands.js";
import type { VideoWorkerCommand } from "./video-protocol.js";
import type { VideoWorkerPresented } from "./video-protocol.js";
import type { VideoWorkerPresentationSettled } from "./video-protocol.js";
import type { VideoWorkerShown } from "./video-protocol.js";
import { VIDEO_SESSION_VIEWPORT } from "./video-protocol.js";
import { encodeVideoDicomwebEnvelope } from "./video-dicomweb.js";
import { decodeVideoQueryReadback, normalizeVideoQueryPoint, normalizeVideoQueryRegion,
  packVideoQueryPacket } from "./video-query.js";
import type { VideoWorkerQuerySettled } from "./video-protocol.js";

/**
 * Literal actual native-shaped result bytes, the exact object
 * `VideoOutcome::to_json` writes: accepted, code, an optional safe error
 * sentence and, on success, the actual opaque epoch beside the accepted
 * source's own metadata object, whose JSON is written verbatim.
 */
function nativeAcceptedBytes(epoch: number, withDisagreements: boolean): Uint8Array {
  const metadata = {
    samples: 60,
    container: "mp4",
    codec: "avc1.640029",
    codedWidth: 64,
    codedHeight: 64,
    visibleWidth: 64,
    visibleHeight: 64,
    audio: false,
    interlaced: false,
    timescale: 25,
    pts: [0, 1],
    colour: {
      matrix_coefficients: 1,
      full_range: false,
      code_point_source: "vui",
      range_source: "vui",
    },
    ...(withDisagreements
      ? {
          disagreements: [
            { field: "rows", declared: 63, expected: 64, basis: "stream" },
            { field: "planarConfiguration", declared: 1, expected: 0, basis: "syntax" },
          ],
        }
      : {}),
  };
  const json = `{"accepted":true,"code":0,"epoch":${epoch},"metadata":${JSON.stringify(metadata)}}`;
  return new TextEncoder().encode(json);
}

function nativeRefusedBytes(code: number, sentence: string): Uint8Array {
  return new TextEncoder().encode(
    `{"accepted":false,"code":${code},"error":${JSON.stringify(sentence)}}`,
  );
}

/**
 * A contradictory success variant: the valid native success shape with
 * only the code or the epoch varied from what the producer emits. The
 * Rust producer never emits one, so this is the validation contract's own
 * negative, not a native behavior claim.
 */
function contradictorySuccessBytes(code: number, epoch: number): Uint8Array {
  const metadata = {
    samples: 60,
    container: "mp4",
    codec: "avc1.640029",
    codedWidth: 64,
    codedHeight: 64,
    visibleWidth: 64,
    visibleHeight: 64,
    audio: false,
    interlaced: false,
    timescale: 25,
    pts: [0, 1],
    colour: {
      matrix_coefficients: 1,
      full_range: false,
      code_point_source: "vui",
      range_source: "vui",
    },
  };
  return new TextEncoder().encode(
    `{"accepted":true,"code":${code},"epoch":${epoch},"metadata":${JSON.stringify(metadata)}}`,
  );
}

/** The opened replies the worker posted, in order. */
interface Posted {
  type: string;
  id: number;
  intent?: number;
  ok: boolean;
  epoch?: number;
  metadata?: Uint8Array;
  code?: number;
  error?: string;
}

/** MPEG-2's stable refusal code, the refusal control's own result. */
const VIDEO_MPEG2 = 3;

/** The mocked glue URL the worker's dynamic import resolves. */
const MODULE_URL = "/test/stub/ocelli_wasm.js";


async function postedOpened(
  handler: WorkerRealm,
  id: number,
  posted: Posted[],
): Promise<Posted> {
  return postedOpenedWithBytes(handler, id, posted, new Uint8Array([1, 2, 3]).buffer);
}

async function postedOpenedWithBytes(
  handler: WorkerRealm,
  id: number,
  posted: Posted[],
  bytes: ArrayBuffer,
): Promise<Posted> {
  handler.onmessage?.(new MessageEvent("message", {
    data: {
      type: "open",
      id,
      intent: 1,
      input: { kind: "instance", bytes },
    } satisfies VideoWorkerCommand,
  }));
  await vi.waitFor(() => expect(posted.some((message) => message.type === "opened" && message.id === id)).toBe(true));
  return posted.find((message) => message.type === "opened" && message.id === id) as Posted;
}

describe("the production worker's open result parser, native schema", () => {
  let posted: Posted[];

  beforeEach(() => {
    posted = [];
    // The recorder rides the stubbed realm's own postMessage.
    vi.stubGlobal("__postedRecorder", (message: Posted) => {
      posted.push(message);
    });
  });

  it("accepts a literal native accepted result and publishes its operation-local facts", async () => {
    // The realm's postMessage pushes into this test's own array through
    // the closure bootWorker installs, so the recorder is the array.
    const realm = await bootWithCollector(nativeAcceptedBytes(4294967295, true));
    const opened = await postedOpened(realm, 1, collector());
    expect(opened).toMatchObject({ type: "opened", id: 1, intent: 1, ok: true, epoch: 4294967295 });
    // The metadata object travelled verbatim into the protocol's bytes,
    // disagreements preserved, no global export read.
    const metadata = JSON.parse(new TextDecoder().decode(opened.metadata as Uint8Array)) as {
      samples: number;
      disagreements?: { field: string; declared: number; expected: number; basis: string }[];
    };
    expect(metadata.samples).toBe(60);
    expect(metadata.disagreements).toEqual([
      { field: "rows", declared: 63, expected: 64, basis: "stream" },
      { field: "planarConfiguration", declared: 1, expected: 0, basis: "syntax" },
    ]);
  });

  it("preserves a refusal result's own code and sentence verbatim", async () => {
    const realm = await bootWithCollector(nativeRefusedBytes(VIDEO_MPEG2, "the MPEG-2 decoder refused the stream or frame"));
    const opened = await postedOpened(realm, 2, collector());
    expect(opened).toMatchObject({
      type: "opened",
      id: 2,
      intent: 1,
      ok: false,
      code: VIDEO_MPEG2,
      error: "the MPEG-2 decoder refused the stream or frame",
    });
    expect(opened.epoch).toBeUndefined();
    expect(opened.metadata).toBeUndefined();
  });

  it("an empty attached input reaches the native open with length zero through a real owned slot", async () => {
    // The native provider refuses malformed empty content by name, so the
    // literal result here is the Instance refusal the real schema names.
    const realm = await bootWithCollector(nativeRefusedBytes(20, "the Part 10 instance was refused: empty body"));
    const opened = await postedOpenedWithBytes(realm, 20, collector(), new ArrayBuffer(0));
    // The composition, not a fake reply: a real zero-length owned bulk
    // allocation, its real ticket, and the native open called with the
    // exact zero length before any refusal travelled back.
    const counts = glueCallCounts();
    expect(counts.allocs).toEqual([0]);
    expect(counts.openLens).toEqual([0]);
    expect(opened).toMatchObject({ type: "opened", ok: false, code: 20 });
  });

  it("a stale show is refused 16 with zero selection commands and zero video_show calls", async () => {
    // The worker accepts a source at epoch 2 through the real open
    // handler and the real native-shaped result.
    const realm = await bootWithCollector(nativeAcceptedBytes(2, false));
    const accepted = await postedOpened(realm, 10, collector());
    expect(accepted).toMatchObject({ ok: true, epoch: 2 });
    // A show under the shell's older adopted epoch 1 is refused by the
    // worker's own source qualification before any selection, decode or
    // state change. The command-side-effect counts are the witness: zero
    // apply_commands and zero video_show, whatever later gates exist.
    glueCalls = { applyCommands: 0, videoShow: 0, allocs: [], openLens: [] };
    realm.onmessage?.(new MessageEvent("message", {
      data: { type: "show", id: 11, index: 1, epoch: 1 } satisfies VideoWorkerCommand,
    }));
    await vi.waitFor(() => expect(collected.some((message) => message.type === "shown" && message.id === 11)).toBe(true));
    const shown = collected.find((message) => message.type === "shown" && message.id === 11) as unknown as {
      ok: boolean;
      code?: number;
    };
    expect(shown.ok).toBe(false);
    expect(shown.code).toBe(16);
    const counts = glueCallCounts();
    expect(counts.applyCommands).toBe(0);
    expect(counts.videoShow).toBe(0);
  });

  it("a current show runs its selection and its video_show", async () => {
    const realm = await bootWithCollector(nativeAcceptedBytes(2, false));
    await postedOpened(realm, 12, collector());
    glueCalls = { applyCommands: 0, videoShow: 0, allocs: [], openLens: [] };
    realm.onmessage?.(new MessageEvent("message", {
      data: { type: "show", id: 13, index: 1, epoch: 2 } satisfies VideoWorkerCommand,
    }));
    await vi.waitFor(() => expect(collected.some((message) => message.type === "shown" && message.id === 13)).toBe(true));
    // The current show moved the selection from 0 to 1 and called
    // video_show exactly once: the counters see real effects.
    const counts = glueCallCounts();
    expect(counts.applyCommands).toBeGreaterThanOrEqual(1);
    expect(counts.videoShow).toBe(1);
  });

  it("a valid retry after a refused result settles by its own outcome", async () => {
    // One boot whose first call refuses and whose second accepts: the
    // actual retry path through the same production handler.
    let calls = 0;
    const realm = await bootDynamic(() => {
      calls += 1;
      return calls === 1
        ? nativeRefusedBytes(VIDEO_MPEG2, "the MPEG-2 decoder refused the stream or frame")
        : nativeAcceptedBytes(7, false);
    });
    const refused = await postedOpened(realm, 3, collector());
    expect(refused).toMatchObject({ ok: false, code: VIDEO_MPEG2 });
    const accepted = await postedOpened(realm, 4, collector());
    expect(accepted).toMatchObject({ ok: true, epoch: 7 });
    const metadata = JSON.parse(new TextDecoder().decode(accepted.metadata as Uint8Array)) as {
      samples: number;
    };
    expect(metadata.samples).toBe(60);
  });

  it("each contradictory success variant is a named worker result failure that keeps the accepted source and permits a valid retry", async () => {
    // One boot whose results vary only the code or the epoch from a valid
    // native-shaped success, through the actual production handler. Each
    // negative gets its own full cycle: a preceding accepted source, the
    // named failure, a current-source show, and a following valid retry.
    let call = 0;
    const realm = await bootDynamic(() => {
      call += 1;
      switch (call) {
        case 1:
          // A valid native-shaped acceptance at epoch 2.
          return nativeAcceptedBytes(2, false);
        case 2:
          // The valid shape varying only the code, at a DIFFERENT epoch:
          // a wrongly accepted result would install epoch 7 and a
          // current-source show under epoch 2 would then be refused
          // stale, so retention cannot pass by reusing the epoch.
          return contradictorySuccessBytes(20, 7);
        case 3:
          // The valid retry after the code negative.
          return nativeAcceptedBytes(2, false);
        case 4:
          // The valid shape varying only the epoch: the reserved zero is
          // not an acceptance.
          return contradictorySuccessBytes(0, 0);
        default:
          // The valid retry after the epoch negative.
          return nativeAcceptedBytes(2, false);
      }
    });
    const accepted = await postedOpened(realm, 40, collector());
    expect(accepted).toMatchObject({ type: "opened", ok: true, epoch: 2 });
    // The contradictory code is a named worker result failure with its
    // own refusal result code and error, never a success: the mocked
    // legacy globals throw, so this reply can only be the operation-local
    // validator's.
    const contradictoryCode = await postedOpened(realm, 41, collector());
    expect(contradictoryCode).toMatchObject({ type: "opened", ok: false, code: 0 });
    expect(contradictoryCode.error).toContain("code is not zero on an acceptance");
    // The preceding accepted source at epoch 2 is retained: a
    // current-source show still runs its selection and its video_show,
    // so the contradictory result neither installed its foreign epoch 7
    // nor reset the accepted one.
    glueCalls = { applyCommands: 0, videoShow: 0, allocs: [], openLens: [] };
    realm.onmessage?.(new MessageEvent("message", {
      data: { type: "show", id: 42, index: 1, epoch: 2 } satisfies VideoWorkerCommand,
    }));
    await vi.waitFor(() => expect(collected.some((message) => message.type === "shown" && message.id === 42)).toBe(true));
    expect(glueCalls.videoShow).toBe(1);
    // The subsequent valid retry settles by its own outcome.
    const retryCode = await postedOpened(realm, 43, collector());
    expect(retryCode).toMatchObject({ type: "opened", ok: true, epoch: 2 });
    // The zero-epoch variant is named the same way, and its own cycle
    // repeats: retained source, current-source show, valid retry.
    const contradictoryEpoch = await postedOpened(realm, 44, collector());
    expect(contradictoryEpoch).toMatchObject({ type: "opened", ok: false, code: 0 });
    expect(contradictoryEpoch.error).toContain("epoch is zero on an acceptance");
    glueCalls = { applyCommands: 0, videoShow: 0, allocs: [], openLens: [] };
    realm.onmessage?.(new MessageEvent("message", {
      data: { type: "show", id: 45, index: 1, epoch: 2 } satisfies VideoWorkerCommand,
    }));
    await vi.waitFor(() => expect(collected.some((message) => message.type === "shown" && message.id === 45)).toBe(true));
    expect(glueCalls.videoShow).toBe(1);
    const retryEpoch = await postedOpened(realm, 46, collector());
    expect(retryEpoch).toMatchObject({ type: "opened", ok: true, epoch: 2 });
  });
});

/** The realm stand-in the worker binds its handler to. */
interface WorkerRealm {
  onmessage: ((event: MessageEvent<VideoWorkerCommand>) => void) | null;
  postMessage: (message: unknown, transfer?: Transferable[]) => void;
  addEventListener: (type: string, listener: (event: unknown) => void) => void;
  removeEventListener: (type: string, listener: (event: unknown) => void) => void;
}

/** The stubbed realm's own self, where the worker bound its handler. */
function realmSelf(): WorkerRealm {
  return self as unknown as WorkerRealm;
}

/** The per-test collector the realm's postMessage pushes into. */
let collected: Posted[] = [];

function collector(): Posted[] {
  return collected;
}

/**
 * Boot the actual worker module with a result factory, so one realm can
 * answer differently per call. The realm's postMessage pushes into this
 * module's own collector array.
 */
/** The call counters the stale-show and empty-input controls observe. */
interface GlueCalls {
  applyCommands: number;
  videoShow: number;
  allocs: number[];
  openLens: number[];
}

let glueCalls: GlueCalls = { applyCommands: 0, videoShow: 0, allocs: [], openLens: [] };

async function bootDynamic(result: () => Uint8Array): Promise<WorkerRealm> {
  vi.resetModules();
  collected = [];
  glueCalls = { applyCommands: 0, videoShow: 0, allocs: [], openLens: [] };
  // The session's copied state reads selection 0, the fake's own truth.
  const stateBytes = new Uint8Array(64);
  new DataView(stateBytes.buffer).setUint32(0, 0, true);
  const namespace = {
    default: async () => ({ memory: new WebAssembly.Memory({ initial: 1 }) }),
    install_panic_hook: () => undefined,
    ocelli_version: () => "test",
    bindCpuCanvas: () => undefined,
    resizeCpuCanvas: () => 0,
    publishCpuColor: () => undefined,
    publishCpuConvertedRgb: () => undefined,
    // The real alloc: a zero length is supported and its slot takes a
    // real ticket, so the empty-input control exercises the actual path.
    alloc: (len: number) => {
      glueCalls.allocs.push(len);
      return len >= 0 ? 8 : 0;
    },
    bulk_ticket: () => 7,
    release_bulk: () => 1,
    // Every selection command routes through here, so the count is the
    // discriminator the stale-show control asserts on.
    apply_commands: () => {
      glueCalls.applyCommands += 1;
      return 1;
    },
    copy_state: () => stateBytes,
    video_open: () => Promise.resolve(0),
    video_open_input: (ticket: number, len: number) => {
      glueCalls.openLens.push(len);
      void ticket;
      return Promise.resolve(result());
    },
    video_show: () => {
      glueCalls.videoShow += 1;
      return Promise.resolve(1);
    },
    video_query: () => queryGlobal(21),
    video_error: () => {
      throw new Error("the legacy global export must not be read");
    },
    video_error_code: () => {
      throw new Error("the legacy global export must not be read");
    },
    video_metadata: () => {
      throw new Error("the legacy global export must not be read");
    },
    video_release: () => undefined,
    drain_events: () => new Uint8Array(0),
  };
  vi.doMock(MODULE_URL, () => namespace);
  vi.stubGlobal("self", {
    onmessage: null,
    postMessage: (message: unknown) => collected.push(message as Posted),
    addEventListener: () => undefined,
    removeEventListener: () => undefined,
  } satisfies WorkerRealm);
  await import("./video.worker.js");
  const realm = realmSelf();
  expect(realm.onmessage).toBeTypeOf("function");
  const canvas = { width: 8, height: 8 } as OffscreenCanvas;
  realm.onmessage?.(new MessageEvent("message", {
    data: { type: "start", moduleUrl: MODULE_URL, canvas, cssWidth: 8, cssHeight: 8, dpr: 1 } satisfies VideoWorkerCommand,
  }));
  await vi.waitFor(() => expect(collected.some((message) => message.type === "ready")).toBe(true));
  return realm;
}

async function bootWithCollector(result: Uint8Array): Promise<WorkerRealm> {
  return bootDynamic(() => result);
}

/** The glue call counters of the most recent boot. */
function glueCallCounts(): GlueCalls {
  return glueCalls;
}

/**
 * A 96-byte native state block with the owner triple the presentation
 * controls name, read at the generated offsets: centre 64, width 68,
 * sliceIndex 72, flags 80 with bit 0 the invert flag.
 */
function stateBlock(centre: number, width: number, invert: boolean, sliceIndex = 0): Uint8Array {
  const bytes = new Uint8Array(96);
  const view = new DataView(bytes.buffer);
  view.setFloat32(64, centre, true);
  view.setFloat32(68, width, true);
  view.setUint32(72, sliceIndex, true);
  view.setUint32(80, invert ? 1 : 0, true);
  return bytes;
}

/**
 * Boot the actual worker module for the presentation controls, with a
 * configurable publisher result, an apply count result and a mutable state
 * block, plus a realm whose error and messageerror listeners can be
 * dispatched. Module state is fresh on every boot.
 */
async function bootPresentation(config: {
  state?: Uint8Array;
  publish?: () => boolean | undefined;
  applyResult?: () => number;
  resize?: () => number;
  memory?: WebAssembly.Memory;
  query?: (ticket: number, length: number) => Uint8Array;
  open?: () => Promise<Uint8Array>;
  release?: (ticket: number) => number;
  allocate?: () => number;
  queryPost?: (reply: VideoWorkerQuerySettled) => void;
}): Promise<{
  realm: WorkerRealm;
  calls: { apply: number; videoShow: number; videoShowArgs: number[]; publish: number; drains: number; resizes: number };
  dispatchError: () => void;
  dispatchMessageError: () => void;
}> {
  vi.resetModules();
  collected = [];
  glueCalls = { applyCommands: 0, videoShow: 0, allocs: [], openLens: [] };
  const state = config.state ?? new Uint8Array(64);
  const memory = config.memory ?? new WebAssembly.Memory({ initial: 2 });
  const calls = { apply: 0, videoShow: 0, videoShowArgs: [] as number[], publish: 0, drains: 0, resizes: 0 };
  const listeners = new Map<string, ((event: unknown) => void)[]>();
  const namespace = {
    default: async () => ({ memory }),
    install_panic_hook: () => undefined,
    ocelli_version: () => "test",
    bindCpuCanvas: () => undefined,
    resizeCpuCanvas: () => {
      calls.resizes += 1;
      return config.resize?.() ?? 0;
    },
    publishCpuColor: () => undefined,
    publishCpuConvertedRgb: () => {
      calls.publish += 1;
      return config.publish?.();
    },
    alloc: (len: number) => {
      glueCalls.allocs.push(len);
      return config.allocate?.() ?? 8;
    },
    bulk_ticket: () => 7,
    release_bulk: (ticket: number) => config.release?.(ticket) ?? 1,
    apply_commands: () => {
      calls.apply += 1;
      glueCalls.applyCommands += 1;
      return config.applyResult?.() ?? 1;
    },
    copy_state: () => state,
    video_open: () => Promise.resolve(0),
    video_open_input: (ticket: number, len: number) => {
      glueCalls.openLens.push(len);
      void ticket;
      return config.open?.() ?? Promise.resolve(nativeAcceptedBytes(2, false));
    },
    video_show: (index: number) => {
      calls.videoShow += 1;
      calls.videoShowArgs.push(index);
      glueCalls.videoShow += 1;
      return Promise.resolve(1);
    },
    video_query: (ticket: number, length: number) => config.query?.(ticket, length) ?? new Uint8Array(),
    video_error: () => {
      throw new Error("the legacy global export must not be read");
    },
    video_error_code: () => {
      throw new Error("the legacy global export must not be read");
    },
    video_metadata: () => {
      throw new Error("the legacy global export must not be read");
    },
    video_release: () => undefined,
    drain_events: () => {
      calls.drains += 1;
      return new Uint8Array(0);
    },
  };
  vi.doMock(MODULE_URL, () => namespace);
  vi.stubGlobal("self", {
    onmessage: null,
    postMessage: (message: unknown, transfer?: Transferable[]) => {
      const reply = message as VideoWorkerQuerySettled;
      if (reply.type === "querySettled") config.queryPost?.(reply);
      collected.push((transfer === undefined ? message : structuredClone(message, { transfer })) as Posted);
    },
    addEventListener: (type: string, listener: (event: unknown) => void) => {
      const list = listeners.get(type) ?? [];
      list.push(listener);
      listeners.set(type, list);
    },
    removeEventListener: () => undefined,
  } satisfies WorkerRealm);
  await import("./video.worker.js");
  const realm = realmSelf();
  expect(realm.onmessage).toBeTypeOf("function");
  const canvas = { width: 8, height: 8 } as OffscreenCanvas;
  realm.onmessage?.(new MessageEvent("message", {
    data: { type: "start", moduleUrl: MODULE_URL, canvas, cssWidth: 8, cssHeight: 8, dpr: 1 } satisfies VideoWorkerCommand,
  }));
  await vi.waitFor(() => expect(collected.some((message) => message.type === "ready")).toBe(true));
  return {
    realm,
    calls,
    dispatchError: () => {
      for (const listener of listeners.get("error") ?? []) {
        listener(new Event("error"));
      }
    },
    dispatchMessageError: () => {
      for (const listener of listeners.get("messageerror") ?? []) {
        listener(new Event("messageerror"));
      }
    },
  };
}

/** Send one presentation packet and wait for its settled reply. */
async function postedPresentation(
  realm: WorkerRealm,
  id: number,
  epoch: number,
  commands: ArrayBuffer,
): Promise<VideoWorkerPresentationSettled> {
  // Search only the replies this call produces: a reused id's earlier
  // reply must never answer a second send.
  const from = collected.length;
  realm.onmessage?.(new MessageEvent("message", {
    data: { type: "presentation", id, epoch, commands } satisfies VideoWorkerCommand,
  }));
  await vi.waitFor(() => expect(
    collected.slice(from).some((message) => message.type === "presentationSettled" && message.id === id),
  ).toBe(true));
  return collected.slice(from).find((message) => message.type === "presentationSettled" && message.id === id) as VideoWorkerPresentationSettled;
}

/** Open one source at the mocked epoch 2 through the real open handler. */
async function openedSource(realm: WorkerRealm): Promise<void> {
  await postedOpened(realm, 1, collector());
}

/** Send one changed-extent resize and wait for its own presented ack. */
async function postedResize(
  realm: WorkerRealm,
  geometry: number,
  epoch: number,
): Promise<VideoWorkerPresented> {
  const from = collected.length;
  realm.onmessage?.(new MessageEvent("message", {
    data: { type: "resize", epoch, geometry, cssWidth: 48, cssHeight: 48, dpr: 1 } satisfies VideoWorkerCommand,
  }));
  await vi.waitFor(() => expect(
    (collected.slice(from) as unknown as VideoWorkerPresented[])
      .some((message) => message.type === "presented" && message.geometry === geometry),
  ).toBe(true));
  return (collected.slice(from) as unknown as VideoWorkerPresented[])
    .find((message) => message.type === "presented" && message.geometry === geometry) as VideoWorkerPresented;
}

/** Send one current-source show and wait for its own shown reply. */
async function postedShow(
  realm: WorkerRealm,
  id: number,
  index: number,
  epoch: number,
): Promise<VideoWorkerShown> {
  const from = collected.length;
  realm.onmessage?.(new MessageEvent("message", {
    data: { type: "show", id, index, epoch } satisfies VideoWorkerCommand,
  }));
  await vi.waitFor(() => expect(
    collected.slice(from).some((message) => message.type === "shown" && message.id === id),
  ).toBe(true));
  return collected.slice(from).find((message) => message.type === "shown" && message.id === id) as VideoWorkerShown;
}

/** Pack one SetWindow and one SetInvert the way the shell's flush does. */
function presentationBuffer(centre: number, width: number, invert: boolean | null): ArrayBuffer {
  const commands: unknown[] = [];
  if (!Number.isNaN(centre)) {
    commands.push({ kind: "SetWindow", centre, width, function: "linear" });
  }
  if (invert !== null) {
    commands.push({ kind: "SetInvert", invert: invert ? "inverse" : "identity" });
  }
  return packCommands(VIDEO_SESSION_VIEWPORT, commands as never[]).slice().buffer as ArrayBuffer;
}

describe("the production worker's presentation handler", () => {
  it("the ready reply carries the actual native owner readback", async () => {
    const booted = await bootPresentation({ state: stateBlock(85, 40, true) });
    const ready = collected.find((message) => message.type === "ready") as unknown as {
      presentation?: { centre: number; width: number; invert: boolean };
    };
    expect(ready.presentation).toEqual({ centre: 85, width: 40, invert: true });
    void booted;
  });

  it("a valid choice with no committed frame accepts without publication, decode or show", async () => {
    // The publisher reports false: no new publication, the no-frame case.
    // The source at epoch 2 is opened first, so the choice matches it.
    // One refused packet first: its own actual ack is the revision
    // baseline the accepted choice's effect is measured against.
    let applies = 0;
    const booted = await bootPresentation({
      state: stateBlock(85, 40, true),
      applyResult: () => {
        applies += 1;
        return applies === 1 ? 0 : 1;
      },
      publish: () => false,
    });
    await openedSource(booted.realm);
    const baseline = await postedPresentation(booted.realm, 19, 2, presentationBuffer(85, 40, null));
    expect(baseline.ok).toBe(false);
    expect(baseline.code).toBe(0);
    const settled = await postedPresentation(booted.realm, 20, 2, presentationBuffer(85, 40, null));
    expect(settled).toMatchObject({ type: "presentationSettled", id: 20, ok: true });
    expect(settled.presentation).toEqual({ centre: 85, width: 40, invert: true });
    expect(settled.error).toBeUndefined();
    // The acceptance-only invalidation: exactly one revision increment
    // over the refused packet's own ack, with the association cleared.
    expect(settled.canvasRevision).toBe(baseline.canvasRevision + 1);
    expect(settled.presentedIndex).toBeNull();
    // The batch applied once through the owned sink, the publisher ran and
    // answered no, and no show or ring drain happened for a choice.
    expect(booted.calls.apply).toBe(2);
    expect(booted.calls.publish).toBe(1);
    expect(booted.calls.videoShow).toBe(0);
    expect(booted.calls.drains).toBe(0);
  });

  it("a confirmed repaint advances the revision twice over the actual baseline, records the selected index and drains the ring once", async () => {
    // One refused packet first: its actual ack is the baseline the two
    // increments are measured against.
    let applies = 0;
    const booted = await bootPresentation({
      state: stateBlock(85, 40, true, 5),
      applyResult: () => {
        applies += 1;
        return applies === 1 ? 0 : 1;
      },
      publish: () => true,
    });
    await openedSource(booted.realm);
    const baseline = await postedPresentation(booted.realm, 20, 2, presentationBuffer(85, 40, null));
    expect(baseline.ok).toBe(false);
    const settled = await postedPresentation(booted.realm, 21, 2, presentationBuffer(85, 40, null));
    expect(settled.ok).toBe(true);
    expect(settled.presentation).toEqual({ centre: 85, width: 40, invert: true });
    // The logical invalidation and the confirmed repaint: exactly two
    // increments over the refused packet's own ack, with the actual index.
    expect(settled.canvasRevision).toBe(baseline.canvasRevision + 2);
    expect(settled.presentedIndex).toBe(5);
    expect(settled.events).toBeNull(); // the mock drains zero bytes, the null copy
    expect(booted.calls.drains).toBe(1);
  });

  it("a failed publication leaves the choice accepted with a named code 0 error", async () => {
    let applies = 0;
    const booted = await bootPresentation({
      state: stateBlock(85, 40, false),
      applyResult: () => {
        applies += 1;
        return applies === 1 ? 0 : 1;
      },
      publish: () => {
        throw new Error("canvas blit failed");
      },
    });
    await openedSource(booted.realm);
    const baseline = await postedPresentation(booted.realm, 21, 2, presentationBuffer(85, 40, null));
    expect(baseline.ok).toBe(false);
    const settled = await postedPresentation(booted.realm, 22, 2, presentationBuffer(85, 40, null));
    expect(settled.ok).toBe(true);
    expect(settled.code).toBe(0);
    expect(settled.error).toBe("canvas blit failed");
    expect(settled.presentation).toEqual({ centre: 85, width: 40, invert: false });
    // The unpainted acceptance still advanced the invalidation once.
    expect(settled.canvasRevision).toBe(baseline.canvasRevision + 1);
    expect(settled.presentedIndex).toBeNull();
    // The accepted choice fenced its id: the same id is a replay now.
    const replay = await postedPresentation(booted.realm, 22, 2, presentationBuffer(20, 40, null));
    expect(replay.ok).toBe(false);
    expect(replay.code).toBe(16);
    expect(booted.calls.apply).toBe(2);
  });

  it("an older nonboolean publisher result is a named code 0 publication error with no claimed repaint", async () => {
    let applies = 0;
    const booted = await bootPresentation({
      state: stateBlock(85, 40, false),
      applyResult: () => {
        applies += 1;
        return applies === 1 ? 0 : 1;
      },
      publish: () => undefined,
    });
    await openedSource(booted.realm);
    const baseline = await postedPresentation(booted.realm, 22, 2, presentationBuffer(85, 40, null));
    expect(baseline.ok).toBe(false);
    const settled = await postedPresentation(booted.realm, 23, 2, presentationBuffer(85, 40, null));
    expect(settled.ok).toBe(true);
    expect(settled.code).toBe(0);
    expect(settled.error).toContain("did not report a boolean");
    expect(settled.canvasRevision).toBe(baseline.canvasRevision + 1);
    expect(settled.presentedIndex).toBeNull();
    expect(booted.calls.drains).toBe(0);
  });

  it("count 0 refuses with code 0 and preserves an occupied association and the revision", async () => {
    // A confirmed repaint occupies the association first: the actual ack
    // baseline the refusal is measured against. The refusal then preserves
    // both the revision and that association, and the fence stays.
    let applies = 0;
    const booted = await bootPresentation({
      state: stateBlock(85, 40, true, 5),
      applyResult: () => {
        applies += 1;
        return applies === 2 ? 0 : 1;
      },
      publish: () => true,
    });
    await openedSource(booted.realm);
    const painted = await postedPresentation(booted.realm, 24, 2, presentationBuffer(85, 40, null));
    expect(painted.ok).toBe(true);
    expect(painted.presentedIndex).toBe(5);
    const refused = await postedPresentation(booted.realm, 25, 2, presentationBuffer(20, 40, null));
    expect(refused.ok).toBe(false);
    expect(refused.code).toBe(0);
    expect(refused.canvasRevision).toBe(painted.canvasRevision);
    expect(refused.presentedIndex).toBe(5);
    expect(booted.calls.publish).toBe(1);
    // The fence did not advance through the refusal, so the same id
    // applies again.
    const retry = await postedPresentation(booted.realm, 25, 2, presentationBuffer(85, 40, null));
    expect(retry.ok).toBe(true);
    expect(applies).toBe(3);
  });

  it("a replayed packet at or below the fence refuses 16 before any native application", async () => {
    const booted = await bootPresentation({ state: stateBlock(85, 40, false) });
    await openedSource(booted.realm);
    const first = await postedPresentation(booted.realm, 30, 2, presentationBuffer(85, 40, null));
    expect(first.ok).toBe(true);
    expect(booted.calls.apply).toBe(1);
    // The exact same packet again, and an older one: both replays.
    const replay = await postedPresentation(booted.realm, 30, 2, presentationBuffer(85, 40, null));
    const older = await postedPresentation(booted.realm, 29, 2, presentationBuffer(20, 40, null));
    expect(replay.ok).toBe(false);
    expect(replay.code).toBe(16);
    expect(older.ok).toBe(false);
    expect(older.code).toBe(16);
    expect(booted.calls.apply).toBe(1);
    // A genuinely newer packet still applies.
    const next = await postedPresentation(booted.realm, 31, 2, presentationBuffer(20, 40, null));
    expect(next.ok).toBe(true);
    expect(booted.calls.apply).toBe(2);
  });

  it("a choice under a foreign source epoch accepts without publishing foreign pixels", async () => {
    const booted = await bootPresentation({ state: stateBlock(85, 40, false), publish: () => true });
    // The worker's accepted epoch is 2; the packet names 9.
    const settled = await postedPresentation(booted.realm, 32, 9, presentationBuffer(85, 40, null));
    expect(settled.ok).toBe(true);
    expect(settled.presentation).toEqual({ centre: 85, width: 40, invert: false });
    // The choice belongs to the viewport: accepted, but no draw ran.
    expect(settled.presentedIndex).toBeNull();
    expect(booted.calls.publish).toBe(0);
    expect(booted.calls.videoShow).toBe(0);
  });

  it("release retires the producer before a late packet can apply or draw", async () => {
    const booted = await bootPresentation({ state: stateBlock(85, 40, false), publish: () => true });
    // The release runs first; the late packet is the replay-probe control.
    booted.realm.onmessage?.(new MessageEvent("message", {
      data: { type: "release" } satisfies VideoWorkerCommand,
    }));
    const settled = await postedPresentation(booted.realm, 33, 2, presentationBuffer(85, 40, null));
    expect(settled.ok).toBe(false);
    expect(settled.code).toBe(17);
    expect(settled.presentation).toBeNull();
    expect(booted.calls.apply).toBe(0);
    expect(booted.calls.publish).toBe(0);
  });

  it("a terminal error marks the presentation path 0 without swallowing the error and without blocking a later open", async () => {
    const booted = await bootPresentation({ state: stateBlock(85, 40, false), publish: () => true });
    booted.dispatchError();
    const settled = await postedPresentation(booted.realm, 34, 2, presentationBuffer(85, 40, null));
    expect(settled.ok).toBe(false);
    expect(settled.code).toBe(0);
    expect(booted.calls.apply).toBe(0);
    expect(booted.calls.publish).toBe(0);
    // The late native open acceptance the worker-error control permits
    // stays allowed: a fresh open is not gated by the presentation
    // terminal mark.
    const opened = await postedOpened(booted.realm, 35, collector());
    expect(opened.ok).toBe(true);
  });

  it("a messageerror observation marks the presentation path terminal the same way", async () => {
    const booted = await bootPresentation({ state: stateBlock(85, 40, false) });
    booted.dispatchMessageError();
    const settled = await postedPresentation(booted.realm, 36, 2, presentationBuffer(85, 40, null));
    expect(settled.ok).toBe(false);
    expect(settled.code).toBe(0);
    expect(booted.calls.apply).toBe(0);
  });

  it("a malformed readback settles honestly with a null presentation", async () => {
    // A 64-byte block is not a state block: readViewportState refuses it.
    const booted = await bootPresentation({ state: new Uint8Array(64), publish: () => true });
    const settled = await postedPresentation(booted.realm, 37, 2, presentationBuffer(85, 40, null));
    expect(settled.ok).toBe(true);
    expect(settled.presentation).toBeNull();
  });
});

describe("the production worker's show and resize publishers", () => {
  it("a changed resize whose publisher answers false clears only, with a null association and its own failed acknowledgement", async () => {
    // One successful show first: the actual baseline revision and
    // association the failed resize's ack is measured against. The
    // publisher's sequence is true for that show, false for the first
    // resize, true for the second.
    let publications = 0;
    const booted = await bootPresentation({
      state: stateBlock(85, 40, false, 0),
      resize: () => 1,
      publish: () => {
        publications += 1;
        return publications === 2 ? false : true;
      },
    });
    await openedSource(booted.realm);
    const shown = await postedShow(booted.realm, 50, 0, 2);
    expect(shown).toMatchObject({ type: "shown", id: 50, ok: true, index: 0 });
    expect(shown.presentedIndex).toBe(0);
    // The changed extent with a false publisher: the clear above is the
    // resize's only effect. The ack is its own failed publication, stamped
    // with the worker's accepted epoch and the request's geometry, with a
    // null association and no successful-publication increment.
    const failed = await postedResize(booted.realm, 51, 2);
    expect(failed).toMatchObject({
      type: "presented",
      epoch: 2,
      geometry: 51,
      ok: false,
      changed: true,
      presentedIndex: null,
    });
    expect(failed.canvasRevision).toBe(shown.canvasRevision + 1);
    expect(failed.error).toBe("the resized canvas could not be republished");
    // The next changed resize with a true publisher succeeds through the
    // same consumer: clear plus publication, the actual index, and the
    // positive control the failure is measured against.
    const republished = await postedResize(booted.realm, 52, 2);
    expect(republished).toMatchObject({
      type: "presented",
      epoch: 2,
      geometry: 52,
      ok: true,
      changed: true,
      presentedIndex: 0,
    });
    expect(republished.canvasRevision).toBe(failed.canvasRevision + 2);
    // Three publications ran, but only the successful show and the true
    // resize's own path ran: the failed publication drained no ring and
    // the resize path drains none at all.
    expect(booted.calls.publish).toBe(3);
    expect(booted.calls.resizes).toBe(2);
    expect(booted.calls.drains).toBe(1);
  });

  it("a show whose publisher answers false settles as its own failed publication, retaining the earlier association", async () => {
    // One successful show first: the actual revision and association the
    // false show is measured against. The publisher is true, then false.
    let publications = 0;
    const booted = await bootPresentation({
      state: stateBlock(85, 40, false, 0),
      publish: () => {
        publications += 1;
        return publications === 2 ? false : true;
      },
    });
    await openedSource(booted.realm);
    const shown = await postedShow(booted.realm, 60, 0, 2);
    expect(shown).toMatchObject({ type: "shown", id: 60, ok: true, index: 0 });
    expect(shown.presentedIndex).toBe(0);
    // The explicit false after the accepted commit, requested at the
    // distinct valid index 5: its own named failed-publication reply with
    // code 0, no successful-publication revision, no ring drain, and the
    // index 0 association retained. The reply echoes the requested index 5
    // as `index`, so an implementation that wrongly claimed the requested
    // index as the association would read presentedIndex 5 here and fail
    // against the expected 0.
    const failed = await postedShow(booted.realm, 61, 5, 2);
    expect(failed).toMatchObject({
      type: "shown",
      id: 61,
      index: 5,
      ok: false,
      code: 0,
      events: null,
      presentedIndex: 0,
    });
    expect(failed.canvasRevision).toBe(shown.canvasRevision);
    expect(failed.error).toBe("the committed frame was not published");
    // Both shows were delegated to the mocked native port's video_show
    // under their own request indices, but only the successful one
    // drained the ring.
    expect(booted.calls.videoShowArgs).toEqual([0, 5]);
    expect(booted.calls.videoShow).toBe(2);
    expect(booted.calls.publish).toBe(2);
    expect(booted.calls.drains).toBe(1);
  });

  it("a declared legacy void publisher result keeps the existing show and resize success behavior", async () => {
    // An older supplied module that returns undefined keeps the declared
    // void behavior of these two consumers: the show publishes its
    // revision and index, and a changed resize publishes clear plus
    // redraw, exactly as before the boolean contract.
    const booted = await bootPresentation({
      state: stateBlock(85, 40, false, 0),
      resize: () => 1,
      publish: () => undefined,
    });
    await openedSource(booted.realm);
    const shown = await postedShow(booted.realm, 70, 0, 2);
    expect(shown).toMatchObject({
      type: "shown",
      id: 70,
      ok: true,
      index: 0,
      presentedIndex: 0,
    });
    expect(shown.error).toBeUndefined();
    const resized = await postedResize(booted.realm, 71, 2);
    expect(resized).toMatchObject({
      type: "presented",
      epoch: 2,
      geometry: 71,
      ok: true,
      changed: true,
      presentedIndex: 0,
    });
    expect(resized.canvasRevision).toBe(shown.canvasRevision + 2);
    expect(resized.error).toBeUndefined();
  });
});

/** The recorded five-argument video_open_input call the kind2 controls observe. */
interface RecordedOpen {
  ticket: number;
  len: number;
  kind: number;
  uid: string;
  bitsStored: number;
  /** The bulk-slot window copied at call time, null when the length is zero. */
  slot: Uint8Array | null;
}

interface OpenResult {
  bytes: Uint8Array;
  delayMs?: number;
}

/**
 * Boot the actual worker with a video_open_input mock that records its
 * exact five arguments and the bulk-slot window at call time, then resolves
 * each call through the factory on its own delay. The legacy global exports
 * throw, as in every boot here, so any read of them names itself in a reply.
 */
async function bootRecordedOpens(
  results: (call: number) => OpenResult,
): Promise<{ realm: WorkerRealm; calls: RecordedOpen[] }> {
  vi.resetModules();
  collected = [];
  glueCalls = { applyCommands: 0, videoShow: 0, allocs: [], openLens: [] };
  const memory = new WebAssembly.Memory({ initial: 1 });
  const calls: RecordedOpen[] = [];
  const stateBytes = new Uint8Array(64);
  new DataView(stateBytes.buffer).setUint32(0, 0, true);
  const namespace = {
    default: async () => ({ memory }),
    install_panic_hook: () => undefined,
    ocelli_version: () => "test",
    bindCpuCanvas: () => undefined,
    resizeCpuCanvas: () => 0,
    publishCpuColor: () => undefined,
    publishCpuConvertedRgb: () => undefined,
    alloc: (len: number) => {
      glueCalls.allocs.push(len);
      return 8;
    },
    bulk_ticket: () => 7,
    release_bulk: () => 1,
    apply_commands: () => {
      glueCalls.applyCommands += 1;
      return 1;
    },
    copy_state: () => stateBytes,
    video_open: () => Promise.resolve(0),
    video_open_input: (
      ticket: number,
      len: number,
      kind: number,
      uid: string,
      bitsStored: number,
    ) => {
      glueCalls.openLens.push(len);
      const slot = len === 0 ? null : new Uint8Array(memory.buffer, 8, len).slice();
      calls.push({ ticket, len, kind, uid, bitsStored, slot });
      const result = results(calls.length);
      return new Promise<Uint8Array>((resolve) => {
        setTimeout(() => resolve(result.bytes), result.delayMs ?? 0);
      });
    },
    video_show: () => {
      glueCalls.videoShow += 1;
      return Promise.resolve(1);
    },
    video_query: () => queryGlobal(21),
    video_error: () => {
      throw new Error("the legacy global export must not be read");
    },
    video_error_code: () => {
      throw new Error("the legacy global export must not be read");
    },
    video_metadata: () => {
      throw new Error("the legacy global export must not be read");
    },
    video_release: () => undefined,
    drain_events: () => new Uint8Array(0),
  };
  vi.doMock(MODULE_URL, () => namespace);
  vi.stubGlobal("self", {
    onmessage: null,
    postMessage: (message: unknown) => collected.push(message as Posted),
    addEventListener: () => undefined,
    removeEventListener: () => undefined,
  } satisfies WorkerRealm);
  await import("./video.worker.js");
  const realm = realmSelf();
  expect(realm.onmessage).toBeTypeOf("function");
  const canvas = { width: 8, height: 8 } as OffscreenCanvas;
  realm.onmessage?.(new MessageEvent("message", {
    data: { type: "start", moduleUrl: MODULE_URL, canvas, cssWidth: 8, cssHeight: 8, dpr: 1 } satisfies VideoWorkerCommand,
  }));
  await vi.waitFor(() => expect(collected.some((message) => message.type === "ready")).toBe(true));
  return { realm, calls };
}

/** Native global query bytes, independent of the production query encoder. */
function queryGlobal(code: number): Uint8Array {
  const bytes = new Uint8Array(12), view = new DataView(bytes.buffer);
  view.setUint32(0, 1, true); view.setUint32(4, code, true);
  return bytes;
}

function queryPacket(canvasRevision: number, options: {
  epoch?: number; frame?: number; reverse?: boolean; polygon?: boolean;
} = {}) {
  const target = { epoch: options.epoch ?? 2, frame: options.frame ?? 0, revision: canvasRevision };
  const point = normalizeVideoQueryPoint({ ...target, requestId: 2 ** 40 + 1, column: 1, row: 0 });
  const region = normalizeVideoQueryRegion({ ...target, requestId: 2 ** 40 + 2, region: options.polygon
    ? { kind: "polygon", points: Array.from({ length: 4000 }, (_, i) => ({ column: i, row: 0 })) }
    : { kind: "rectangle", corner: { column: -0.5, row: -0.5 }, opposite: { column: 1.5, row: 0.5 } } });
  const rows = options.reverse ? [region, point] : [point, region];
  return { id: rows[0]?.requestId ?? 0, commands: packVideoQueryPacket(rows), target };
}

function sendQuery(realm: WorkerRealm, packet: ReturnType<typeof queryPacket>): VideoWorkerQuerySettled {
  const from = collected.length;
  const command = structuredClone({ type: "query", id: packet.id, commands: packet.commands } as const,
    { transfer: [packet.commands] });
  realm.onmessage?.(new MessageEvent("message", { data: command }));
  const reply = collected.slice(from).find(item => item.type === "querySettled");
  expect(reply).toBeDefined();
  return reply as unknown as VideoWorkerQuerySettled;
}

async function queryShown(realm: WorkerRealm): Promise<VideoWorkerShown> {
  const shown = await postedShow(realm, 5, 0, 2);
  expect(shown.ok).toBe(true);
  expect(shown.presentedIndex).toBe(0);
  return shown;
}

describe("the actual worker's private query transport", () => {
  it("transfers the full224-byte mixed scalar readback without clipping native values", async () => {
    let revision = 0;
    const boot = await bootPresentation({ state: stateBlock(128, 256, false), query: () => {
      // Independent native-shaped52/144 payloads from the approved3x2 fixture.
      const bytes = new Uint8Array(224), view = new DataView(bytes.buffer);
      view.setUint32(0, 1, true); view.setUint32(8, 2, true);
      for (const [at, kind, payload, id] of [[12, 1, 52, 2 ** 40 + 1], [72, 2, 144, 2 ** 40 + 2]]) {
        if (at === undefined || kind === undefined || payload === undefined || id === undefined) throw new Error("fixture row");
        view.setUint16(at, kind, true); view.setUint16(at + 2, 1, true);
        view.setUint32(at + 4, payload, true); view.setBigUint64(at + 8, BigInt(id), true);
        view.setUint32(at + 16, 1, true); view.setUint32(at + 24, 2, true);
        view.setBigUint64(at + 32, BigInt(revision), true);
      }
      view.setUint32(52, 1, true);
      [20, 40, -3.5].forEach((value, i) => view.setFloat32(60 + i * 4, value, true));
      view.setUint32(112, 2, true); view.setFloat64(120, 2, true);
      [15, 5, 10, 20, 30, 10, 20, 40, 148.25, 151.75, -3.5, 300]
        .forEach((value, i) => view.setFloat64(128 + i * 8, value, true));
      return bytes;
    } });
    await openedSource(boot.realm); const shown = await queryShown(boot.realm); revision = shown.canvasRevision;
    const packet = queryPacket(revision), reply = sendQuery(boot.realm, packet);
    expect(reply.readback?.byteLength).toBe(224);
    if (reply.readback === null) throw new Error("expected mixed scalar readback");
    const result = decodeVideoQueryReadback(reply.readback, { ...packet.target, rows: [
      { kind: 1, requestId: 2 ** 40 + 1, column: 1, row: 0 }, { kind: 2, requestId: 2 ** 40 + 2 },
    ] });
    const p = result.records.find(item => item.kind === 1), r = result.records.find(item => item.kind === 2);
    expect(p?.ok && p.kind === 1 && p.rgb).toEqual([20, 40, -3.5]);
    expect(r?.ok && r.kind === 2 && r.b).toEqual({ mean: 148.25, sd: 151.75, min: -3.5, max: 300 });
  });

  it("observes accepted A while candidate B waits, then B still accepts under its own intent", async () => {
    let opens = 0, reads = 0;
    let finishB: ((bytes: Uint8Array) => void) | undefined;
    const boot = await bootPresentation({ state: stateBlock(128, 256, false),
      open: () => ++opens === 1 ? Promise.resolve(nativeAcceptedBytes(2, false))
        : new Promise(resolve => { finishB = resolve; }),
      query: () => { reads += 1; return queryGlobal(21); } });
    await openedSource(boot.realm); const shown = await queryShown(boot.realm);
    boot.realm.onmessage?.(new MessageEvent("message", { data: { type: "open", id: 30, intent: 30,
      input: { kind: "instance", bytes: new Uint8Array([1, 2, 3]).buffer } } satisfies VideoWorkerCommand }));
    expect(finishB).toBeTypeOf("function");
    expect(sendQuery(boot.realm, queryPacket(shown.canvasRevision)).readback?.byteLength).toBe(12);
    expect(reads).toBe(1); expect(opens).toBe(2);
    finishB?.(nativeAcceptedBytes(4, false));
    await vi.waitFor(() => expect(collected.find(item => item.type === "opened" && item.id === 30))
      .toMatchObject({ ok: true, epoch: 4, intent: 30 }));
    expect(sendQuery(boot.realm, queryPacket(shown.canvasRevision)).code).toBe(16);
    expect(reads).toBe(1);
  });

  it("does not recover visible0 when native selection5 has cleared commitment", async () => {
    const state = stateBlock(128, 256, false);
    let reads = 0;
    const boot = await bootPresentation({ state,
      query: () => { reads += 1; return queryGlobal(21); } });
    await openedSource(boot.realm); const shown = await queryShown(boot.realm);
    new DataView(state.buffer).setUint32(72, 5, true);
    const before = structuredClone(boot.calls);
    const reply = sendQuery(boot.realm, queryPacket(shown.canvasRevision));
    expect(reads).toBe(1); expect(boot.calls).toEqual(before);
    if (reply.readback === null) throw new Error("expected native unavailable observation");
    expect(new DataView(reply.readback).getUint32(4, true)).toBe(21);
  });

  it("refuses a cleared resize association and an older effect before native work", async () => {
    let publish = true, reads = 0;
    const boot = await bootPresentation({ state: stateBlock(128, 256, false), resize: () => 1,
      publish: () => publish, query: () => { reads += 1; return queryGlobal(21); } });
    await openedSource(boot.realm); const shown = await queryShown(boot.realm);
    publish = false;
    const resized = await postedResize(boot.realm, 50, 2);
    expect(resized.changed).toBe(true); expect(resized.presentedIndex).toBeNull();
    const before = structuredClone(boot.calls);
    expect(sendQuery(boot.realm, queryPacket(shown.canvasRevision)).code).toBe(16);
    expect(sendQuery(boot.realm, queryPacket(resized.canvasRevision)).code).toBe(21);
    expect(reads).toBe(0); expect(boot.calls).toEqual(before);
  });

  it("refuses malformed and wrongly correlated input without allocating", async () => {
    let reads = 0;
    const boot = await bootPresentation({ state: stateBlock(128, 256, false),
      query: () => { reads += 1; return queryGlobal(21); } });
    await openedSource(boot.realm); const shown = await queryShown(boot.realm);
    const before = glueCallCounts().allocs.length;
    const packet = queryPacket(shown.canvasRevision); packet.id += 1;
    expect(sendQuery(boot.realm, packet).code).toBe(0);
    expect(sendQuery(boot.realm, { ...queryPacket(shown.canvasRevision), commands: new ArrayBuffer(1) }).code).toBe(0);
    expect(reads).toBe(0); expect(glueCallCounts().allocs.length).toBe(before);
  });

  it.each([false, true])("uses one bulk transaction for both kinds and no presentation calls, reverse=%s", async reverse => {
    const memory = new WebAssembly.Memory({ initial: 2 });
    const inputs: Uint8Array[] = [], releases: number[] = [];
    const boot = await bootPresentation({ state: stateBlock(128, 256, false), memory,
      query: (ticket, length) => {
        expect(ticket).toBe(7); inputs.push(new Uint8Array(memory.buffer, 8, length).slice());
        return queryGlobal(21);
      }, release: ticket => { releases.push(ticket); return 1; } });
    await openedSource(boot.realm);
    const shown = await queryShown(boot.realm);
    const before = structuredClone(boot.calls), allocs = glueCallCounts().allocs.length;
    const packet = queryPacket(shown.canvasRevision, { reverse });
    const wire = new Uint8Array(packet.commands.slice(0));
    const reply = sendQuery(boot.realm, packet);
    expect(reply.code).toBe(0); expect(reply.readback).not.toBeNull();
    expect(packet.commands.byteLength).toBe(0);
    expect(inputs).toEqual([wire]); expect(releases).toEqual([7]);
    expect(glueCallCounts().allocs.length).toBe(allocs + 1);
    expect(boot.calls).toEqual(before);
    if (reply.readback === null) throw new Error("expected native readback");
    expect(decodeVideoQueryReadback(reply.readback, { ...packet.target, rows: [] }).globalCode).toBe(21);
  });

  it("admits the maximum packet without materializing polygon geometry in the worker", async () => {
    const lengths: number[] = [];
    const boot = await bootPresentation({ state: stateBlock(128, 256, false),
      query: (_ticket, length) => { lengths.push(length); return queryGlobal(23); } });
    await openedSource(boot.realm); const shown = await queryShown(boot.realm);
    const reply = sendQuery(boot.realm, queryPacket(shown.canvasRevision, { polygon: true }));
    expect(lengths).toEqual([64080]); expect(reply.readback?.byteLength).toBe(12);
  });

  it.each(["epoch", "frame", "revision"] as const)("refuses a stale physical %s before allocating or reading native", async field => {
    let reads = 0;
    const boot = await bootPresentation({ state: stateBlock(128, 256, false),
      query: () => { reads += 1; return queryGlobal(21); } });
    await openedSource(boot.realm); const shown = await queryShown(boot.realm);
    const before = glueCallCounts().allocs.length;
    const packet = queryPacket(shown.canvasRevision + (field === "revision" ? 1 : 0),
      { ...(field === "epoch" ? { epoch: 3 } : {}), ...(field === "frame" ? { frame: 1 } : {}) });
    expect(sendQuery(boot.realm, packet)).toMatchObject({ code: 16, readback: null });
    expect(reads).toBe(0); expect(glueCallCounts().allocs.length).toBe(before);
  });

  it("missing physical association is21, release is17 and terminal error is0", async () => {
    let reads = 0;
    const boot = await bootPresentation({ query: () => { reads += 1; return queryGlobal(21); } });
    expect(sendQuery(boot.realm, queryPacket(0, { epoch: 0 })).code).toBe(21);
    boot.realm.onmessage?.(new MessageEvent("message", { data: { type: "release" } }));
    expect(sendQuery(boot.realm, queryPacket(0, { epoch: 0 })).code).toBe(17);
    boot.dispatchMessageError();
    expect(sendQuery(boot.realm, queryPacket(0, { epoch: 0 })).code).toBe(0);
    expect(reads).toBe(0);
  });

  it("copies readback before release can overwrite it and transfers only that copy", async () => {
    const native = queryGlobal(14);
    let workerOwned: ArrayBuffer | null = null;
    const boot = await bootPresentation({ state: stateBlock(128, 256, false), query: () => native,
      release: () => { native.fill(255); return 1; },
      queryPost: reply => { workerOwned = reply.readback; } });
    await openedSource(boot.realm); const shown = await queryShown(boot.realm);
    const reply = sendQuery(boot.realm, queryPacket(shown.canvasRevision));
    expect(reply.readback).not.toBeNull();
    if (reply.readback === null) throw new Error("expected copied readback");
    expect(new DataView(reply.readback).getUint32(4, true)).toBe(14);
    expect(native.byteLength).toBe(12); expect(native[0]).toBe(255);
    expect(workerOwned !== null && (workerOwned as ArrayBuffer).byteLength).toBe(0);
  });

  it.each([13, 14, 21, 22, 23, 24])("preserves native refusal %s without a show, ring drain or error-slot read", async code => {
    const boot = await bootPresentation({ state: stateBlock(128, 256, false), query: () => queryGlobal(code) });
    await openedSource(boot.realm); const shown = await queryShown(boot.realm);
    const before = structuredClone(boot.calls);
    const reply = sendQuery(boot.realm, queryPacket(shown.canvasRevision));
    expect(reply.code).toBe(0); expect(boot.calls).toEqual(before);
    if (reply.readback === null) throw new Error("expected native refusal");
    expect(new DataView(reply.readback).getUint32(4, true)).toBe(code);
  });

  it("matching cleanup preserves a newer foreign slot while Busy leaves our own slot releasable", async () => {
    let slot = 7, code = 13;
    const releases: number[] = [];
    const boot = await bootPresentation({ state: stateBlock(128, 256, false),
      query: () => { slot = code === 13 ? 99 : 7; return queryGlobal(code); },
      release: ticket => { releases.push(ticket); if (slot === ticket) slot = 0; return 1; } });
    await openedSource(boot.realm); const shown = await queryShown(boot.realm);
    sendQuery(boot.realm, queryPacket(shown.canvasRevision));
    expect(slot).toBe(99); expect(releases).toEqual([7]);
    code = 14; sendQuery(boot.realm, queryPacket(shown.canvasRevision));
    expect(slot).toBe(0); expect(releases).toEqual([7, 7]);
  });

  it.each(["native", "short", "long", "copy", "write", "post", "allocation"] as const)("settles %s failure locally and permits a later query", async fault => {
    let fail = false, reads = 0;
    const releases: number[] = [];
    const boot = await bootPresentation({ state: stateBlock(128, 256, false),
      allocate: () => fail && fault === "allocation" ? 0 : fail && fault === "write" ? 0xfffff : 8,
      query: () => {
        reads += 1;
        if (fail && fault === "native") throw new Error("private native marker");
        if (fail && fault === "copy") {
          const answer = queryGlobal(21);
          answer.slice = () => { throw new Error("copy fault"); };
          return answer;
        }
        return fail && fault === "short" ? new Uint8Array(0)
          : fail && fault === "long" ? new Uint8Array(225) : queryGlobal(21);
      },
      queryPost: reply => { if (fail && fault === "post" && reply.readback !== null) throw new Error("post fault"); },
      release: ticket => { releases.push(ticket); return 1; } });
    await openedSource(boot.realm); const shown = await queryShown(boot.realm);
    fail = true;
    expect(sendQuery(boot.realm, queryPacket(shown.canvasRevision))).toMatchObject({ code: 0, readback: null });
    expect(releases).toEqual(fault === "allocation" ? [] : [7]);
    fail = false;
    expect(sendQuery(boot.realm, queryPacket(shown.canvasRevision)).readback?.byteLength).toBe(12);
    expect(reads).toBe(fault === "allocation" || fault === "write" ? 1 : 2);
  });
});

describe("the production worker's kind2 dicomweb open route", () => {
  /** A synthetic envelope, encoded through the private encoder under test. */
  function rsEnvelope(): ArrayBuffer {
    return encodeVideoDicomwebEnvelope(
      new Uint8Array([1, 2, 3, 4, 5, 6, 7, 8]),
      { type: "wado-rs-instances", boundary: "synthetic+boundary" },
      { studyUid: "1.2.826.0.1.1", seriesUid: "1.2.826.0.1.2", instanceUid: "1.2.826.0.1.3" },
    );
  }

  it("a dicomweb open calls video_open_input with the exact five arguments and its copied envelope, and settles by its own result", async () => {
    const envelope = rsEnvelope();
    const { realm, calls } = await bootRecordedOpens(() => ({
      bytes: nativeAcceptedBytes(77, false),
    }));
    const from = collector().length;
    realm.onmessage?.(new MessageEvent("message", {
      data: { type: "open", id: 80, intent: 5, input: { kind: "dicomweb", bytes: envelope } } satisfies VideoWorkerCommand,
    }));
    await vi.waitFor(() => expect(
      collector().slice(from).some((message) => message.type === "opened" && message.id === 80),
    ).toBe(true));
    const opened = collector().slice(from).find((message) => message.type === "opened") as Posted;
    expect(opened).toMatchObject({ type: "opened", id: 80, intent: 5, ok: true, epoch: 77 });
    // The exact five-argument call: numeric route 2 with the empty and zero
    // auxiliaries, the envelope's own length, and the real bulk ticket.
    expect(calls).toHaveLength(1);
    const recorded = calls[0]!;
    expect(recorded.kind).toBe(2);
    expect(recorded.uid).toBe("");
    expect(recorded.bitsStored).toBe(0);
    expect(recorded.len).toBe(envelope.byteLength);
    expect(recorded.ticket).toBe(7);
    // The envelope's whole byte run sat in the bulk slot at call time, so
    // the input bytes were copied, not transferred.
    expect(recorded.slot).toEqual(new Uint8Array(envelope));
    // Exactly one opened reply for this one request.
    expect(collector().filter((message) => message.type === "opened" && message.id === 80)).toHaveLength(1);
    const metadata = JSON.parse(new TextDecoder().decode(opened.metadata as Uint8Array)) as { samples: number };
    expect(metadata.samples).toBe(60);
  });

  it("a refused dicomweb open settles by its own code and sentence without epoch, metadata or a global read", async () => {
    const envelope = encodeVideoDicomwebEnvelope(
      new Uint8Array([10, 20, 30]),
      { type: "wado-uri-part10" },
      { studyUid: "1.2.826.0.1.1", seriesUid: "1.2.826.0.1.2", instanceUid: "1.2.826.0.1.3" },
    );
    const sentence = "the owned DICOMweb envelope does not carry the owned envelope magic";
    const { realm, calls } = await bootRecordedOpens(() => ({
      bytes: nativeRefusedBytes(20, sentence),
    }));
    const from = collector().length;
    realm.onmessage?.(new MessageEvent("message", {
      data: { type: "open", id: 81, intent: 6, input: { kind: "dicomweb", bytes: envelope } } satisfies VideoWorkerCommand,
    }));
    await vi.waitFor(() => expect(
      collector().slice(from).some((message) => message.type === "opened" && message.id === 81),
    ).toBe(true));
    const opened = collector().slice(from).find((message) => message.type === "opened") as Posted;
    expect(opened).toMatchObject({ type: "opened", id: 81, intent: 6, ok: false, code: 20, error: sentence });
    expect(opened.epoch).toBeUndefined();
    expect(opened.metadata).toBeUndefined();
    expect(calls).toHaveLength(1);
    expect(calls[0]!.kind).toBe(2);
    // The reply's sentence is the operation-local result's own, never the
    // mocked global readout's throw message: the worker did not read it.
    expect(opened.error).not.toContain("legacy global");
  });

  it("two delayed mixed-kind opens each post exactly one opened reply carrying that request's own id, intent and outcome", async () => {
    const dicomwebEnvelope = rsEnvelope();
    // The dicomweb open resolves slowly and accepts; the instance open
    // resolves fast and refuses with its own code.
    const { realm, calls } = await bootRecordedOpens((call) =>
      call === 1
        ? { bytes: nativeAcceptedBytes(11, false), delayMs: 40 }
        : { bytes: nativeRefusedBytes(3, "the MPEG-2 decoder refused the stream or frame"), delayMs: 5 },
    );
    const from = collector().length;
    realm.onmessage?.(new MessageEvent("message", {
      data: { type: "open", id: 90, intent: 7, input: { kind: "dicomweb", bytes: dicomwebEnvelope } } satisfies VideoWorkerCommand,
    }));
    realm.onmessage?.(new MessageEvent("message", {
      data: { type: "open", id: 91, intent: 8, input: { kind: "instance", bytes: new Uint8Array([9, 9, 9]).buffer } } satisfies VideoWorkerCommand,
    }));
    await vi.waitFor(() => expect(
      collector().slice(from).filter((message) => message.type === "opened"),
    ).toHaveLength(2));
    const replies = collector().slice(from).filter((message) => message.type === "opened") as Posted[];
    // One opened reply per request, arriving by its own resolution order:
    // the fast instance refusal first, then the slow envelope acceptance,
    // each echoing its own id and intent and carrying its own outcome.
    expect(replies.map((reply) => [reply.id, reply.intent, reply.ok, reply.epoch, reply.code])).toEqual([
      [91, 8, false, undefined, 3],
      [90, 7, true, 11, undefined],
    ]);
    // The recorded calls preserve each request's numeric kind routing and
    // its own auxiliaries and lengths, one native call per request.
    expect(calls.map((call) => [call.kind, call.uid, call.bitsStored, call.len])).toEqual([
      [2, "", 0, dicomwebEnvelope.byteLength],
      [1, "", 0, 3],
    ]);
  });
});
