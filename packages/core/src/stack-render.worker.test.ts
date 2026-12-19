/**
 * The packaged stack render worker, F-300 AC10, AC16 and AC22, and the lead
 * decisions of 2026-12-09 that bind it.
 *
 * The worker module is imported into a stubbed realm, the
 * `video.worker.test.ts` pattern, and its `start` message names a mocked
 * glue namespace this file owns. The mock records every export call in
 * order, so the tests read what the worker asked the session to do and in
 * which order. The mock keeps only the session facts the worker depends on:
 * a commit drops an installed VOI LUT item (`session.rs`, F-300 decision 6),
 * a window command under an installed item applies nothing
 * (`apply_frame_commands_with_aspect` refuses `Sequence`), the selected
 * slice moves only by `Scroll`, `configure_stack` answers a fresh epoch,
 * and a resident show drops an installed item, since it caches none.
 * Frames arrive on real `MessageChannel` ports.
 */

import { afterEach, describe, expect, it, vi } from "vitest";

import { COMMAND_ID, STATE_SLICE_INDEX_OFFSET, VIEWPORT_STATE_BYTES } from "./generated.js";

const MODULE_URL = "/test/stub/stack-render/ocelli_wasm.js";
const POINTER = 1024;

interface Call {
  readonly name: string;
  readonly args: readonly unknown[];
}

interface FakeRender {
  readonly namespace: Record<string, unknown>;
  readonly calls: Call[];
  trapOnPublish: boolean;
  refuseNextPublish: boolean;
  enforceAdoptedIdentity: boolean;
  /** What `accept_voi_lut(enable 1)` answers. */
  voiAnswer: number;
  /** F-301. The record kinds of every applied batch, in order. */
  readonly batches: number[][];
  /** F-301. The byte of every applied `SetInvert`, 1 inverse, in order. */
  readonly inverts: number[];
  /** F-301. What every `drain_events` answers, null for an empty ring. */
  ring: Uint8Array | null;
  /**
   * F-302. A release answers as if it released and keeps the frame
   * committed, so a resident show answers from the worker's own kept map.
   */
  releaseKeeps: boolean;
  /** The cache export accepts the wire but the session keeps nothing. */
  cacheKeepsNothing: boolean;
  refuseResize: boolean;
}

/** Count the packed records and read the Scroll steps, transport only. */
function records(bytes: Uint8Array): { kind: number; step: number }[] {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const out: { kind: number; step: number }[] = [];
  let offset = 0;
  while (offset + 8 <= bytes.byteLength) {
    const kind = view.getUint16(offset, true);
    const length = view.getUint32(offset + 4, true);
    out.push({ kind, step: kind === COMMAND_ID.Scroll ? view.getInt32(offset + 8, true) : 0 });
    offset += 8 + length;
  }
  return out;
}

function fakeRender(): FakeRender {
  const memory = new WebAssembly.Memory({ initial: 2 });
  const calls: Call[] = [];
  let ticket = 0;
  let allocated = 0;
  let epoch = 0;
  let selected = 0;
  let adopted: number | null = null;
  let lutInstalled = false;
  // Each kept index with the identity the session keys it by: content,
  // columns and rows, so a residency query must name all three.
  const committed = new Map<number, string>();
  const identity = (content: unknown, columns: unknown, rows: unknown): string =>
    `${String(content)} ${String(columns)} ${String(rows)}`;
  const fake: FakeRender = {
    namespace: {},
    calls,
    trapOnPublish: false,
    refuseNextPublish: false,
    enforceAdoptedIdentity: false,
    voiAnswer: 1,
    batches: [],
    inverts: [],
    ring: null,
    releaseKeeps: false,
    cacheKeepsNothing: false,
    refuseResize: false,
  };
  const record = (name: string, args: unknown[]): void => {
    calls.push({ name, args });
  };
  const slot = (len: number): Uint8Array => new Uint8Array(memory.buffer, POINTER, len).slice();
  const apply = (bytes: Uint8Array): number => {
    const list = records(bytes);
    fake.batches.push(list.map((command) => command.kind));
    for (let offset = 0; offset + 8 <= bytes.byteLength; offset += 8 + (bytes[offset + 4] ?? 0)) {
      if ((bytes[offset] ?? 0) === COMMAND_ID.SetInvert) fake.inverts.push(bytes[offset + 8] ?? -1);
    }
    if (lutInstalled && list.some((command) => command.kind === COMMAND_ID.SetWindow)) return 0;
    for (const command of list) if (command.kind === COMMAND_ID.Scroll) selected += command.step;
    return list.length;
  };
  Object.assign(fake.namespace, {
    default: async () => ({ memory }),
    install_panic_hook: () => undefined,
    panic_record_ptr: () => 0,
    panic_record_len: () => 0,
    alloc: (len: number) => {
      allocated = len;
      return POINTER;
    },
    bulk_ticket: () => {
      ticket += 1;
      return ticket;
    },
    release_bulk: (presented: number) => {
      record("release_bulk", [presented]);
      return presented === ticket ? 1 : 0;
    },
    commit_frame: () => 0,
    commit_selected_frame: () => 0,
    commit_cached_frame: (...args: unknown[]) => {
      record("commit_cached_frame", args);
      const index = args[5] as number;
      if (args[6] !== epoch || index !== selected || args[1] !== allocated) return 0;
      committed.set(index, identity(args[7], args[3], args[4]));
      adopted = index;
      lutInstalled = false;
      return 1;
    },
    // F-325. The same accept when the wire is u16 words.
    commit_cached_frame_u16: (...args: unknown[]) => {
      record("commit_cached_frame_u16", args);
      const index = args[5] as number;
      if (args[6] !== epoch || index !== selected || args[1] !== allocated) return 0;
      committed.set(index, identity(args[7], args[3], args[4]));
      adopted = index;
      lutInstalled = false;
      return 1;
    },
    configure_stack: () => {
      epoch += 1;
      selected = 0;
      adopted = null;
      committed.clear();
      lutInstalled = false;
      return epoch;
    },
    apply_commands: (presented: number, len: number) => {
      record("apply_commands", [presented, len]);
      return apply(slot(len));
    },
    apply_frame_commands_with_aspect: (...args: unknown[]) => {
      record("apply_frame_commands_with_aspect", args);
      if (fake.enforceAdoptedIdentity && args[2] !== adopted) return 0;
      return apply(slot(args[1] as number));
    },
    copy_state: () => {
      const state = new Uint8Array(VIEWPORT_STATE_BYTES);
      new DataView(state.buffer).setUint32(STATE_SLICE_INDEX_OFFSET, selected, true);
      return state;
    },
    set_frame_budget: () => 1,
    frame_resident: (index: number, presentedEpoch: number, content: bigint, columns: number, rows: number) =>
      presentedEpoch === epoch && committed.get(index) === identity(content, columns, rows) ? 1 : 0,
    show_resident: (...args: unknown[]) => {
      record("show_resident", args);
      const hit = args[1] === epoch && committed.has(args[0] as number);
      // The session installs the shown frame's cached table or drops any
      // installed one. This fake caches none, so a hit drops it.
      if (hit) {
        adopted = args[0] as number;
        lutInstalled = false;
      }
      return hit ? 1 : 0;
    },
    release_series: (...args: unknown[]) => {
      record("release_series", args);
      if (!fake.releaseKeeps) committed.clear();
      return 1;
    },
    // F-301. Keeps the frame without selecting, installing or drawing it.
    cache_frame: (...args: unknown[]) => {
      record("cache_frame", args);
      const index = args[5] as number;
      if (args[6] !== epoch || args[1] !== allocated) return 0;
      if (!fake.cacheKeepsNothing) committed.set(index, identity(args[7], args[3], args[4]));
      return 1;
    },
    // F-325. The same cache-only accept when the wire is u16 words.
    cache_frame_u16: (...args: unknown[]) => {
      record("cache_frame_u16", args);
      const index = args[5] as number;
      if (args[6] !== epoch || args[1] !== allocated) return 0;
      if (!fake.cacheKeepsNothing) committed.set(index, identity(args[7], args[3], args[4]));
      return 1;
    },
    clearCpuCanvas: () => record("clearCpuCanvas", []),
    set_colour_invert: (...args: unknown[]) => {
      record("set_colour_invert", args);
      return 1;
    },
    // F-302. `boot` keys frame k at index k, so the frame names the index.
    release_frame: (...args: unknown[]) => {
      record("release_frame", args);
      if (fake.releaseKeeps) return committed.has(args[2] as number) ? 1 : 0;
      return committed.delete(args[2] as number) ? 1 : 0;
    },
    request_frame_pressure: () => 0,
    accept_presentation_mask: (...args: unknown[]) => {
      record("accept_presentation_mask", args);
      return 1;
    },
    accept_voi_lut: (...args: unknown[]) => {
      record("accept_voi_lut", args);
      if (args[2] === 1 && fake.voiAnswer !== 1) return fake.voiAnswer;
      lutInstalled = args[2] === 1;
      return 1;
    },
    drain_events: () => {
      record("drain_events", []);
      return (fake.ring ?? new Uint8Array(16)).slice();
    },
    bindCpuCanvas: (...args: unknown[]) => record("bindCpuCanvas", args),
    resizeCpuCanvas: (...args: unknown[]) => {
      record("resizeCpuCanvas", args);
      if (fake.refuseResize) throw new Error("resize refused");
      return 1;
    },
    setCpuInterpolation: (...args: unknown[]) => record("setCpuInterpolation", args),
    publishCpuCanvas: () => {
      record("publishCpuCanvas", []);
      if (fake.trapOnPublish) throw new WebAssembly.RuntimeError("unreachable");
      if (fake.refuseNextPublish) {
        fake.refuseNextPublish = false;
        throw new Error("publication refused");
      }
    },
    publishCpuColor: (photometric: number) => record("publishCpuColor", [photometric]),
  });
  return fake;
}

interface Reply {
  kind: string;
  id?: number;
  ok?: boolean;
  code?: string | number;
  epoch?: number;
  resident?: boolean;
  memoryBytes?: number | null;
  /** F-302. A `released` reply's frame count. */
  count?: number;
}

let replies: Reply[] = [];
let sendToWorker: (data: unknown) => void = () => undefined;
const channels: MessageChannel[] = [];

afterEach(() => {
  for (const channel of channels.splice(0)) {
    channel.port1.close();
    channel.port2.close();
  }
  vi.unstubAllGlobals();
  vi.doUnmock(MODULE_URL);
});

async function reply(kind: string, id: number): Promise<Reply> {
  await vi.waitFor(() => expect(replies.some((r) => r.kind === kind && r.id === id)).toBe(true));
  const found = replies.find((r) => r.kind === kind && r.id === id);
  if (found === undefined) throw new Error("unreachable");
  return found;
}

/** Boot, bind, install a stack of `frames` and connect one decode port. */
async function boot(
  fake: FakeRender,
  frames = 2,
  bindOptions: { dpr?: number; petInterpolation?: "linear" } = {},
): Promise<{
  send: (data: unknown) => void;
  decodePort: () => DecodePort;
  epoch: number;
}> {
  vi.resetModules();
  replies = [];
  vi.doMock(MODULE_URL, () => fake.namespace);
  vi.stubGlobal("self", {
    onmessage: null,
    postMessage: (message: Reply) => replies.push(message),
  });
  await import("./stack-render.worker.js");
  const realm = self as unknown as { onmessage: ((event: { data: unknown }) => void) | null };
  expect(realm.onmessage).toBeTypeOf("function");
  const send = (data: unknown): void => realm.onmessage?.({ data });
  sendToWorker = send;
  send({ kind: "start", module: MODULE_URL });
  send({ kind: "bind", id: 1, canvas: { width: 200, height: 100 }, width: 200, height: 100, dpr: 1, ...bindOptions });
  await vi.waitFor(() => expect(replies.find(({ id }) => id === 1)).toBeDefined());
  expect(replies.find(({ id }) => id === 1)).toMatchObject({ kind: "ready", ok: true });
  const keys = Array.from({ length: frames }, (_, frame) => ({ series: 1n, instance: 1, frame }));
  send({ kind: "stack", id: 2, keys });
  const epoch = (await reply("stack", 2)).epoch ?? 0;
  let portId = 10;
  const decodePort = (): DecodePort => {
    const channel = new MessageChannel();
    channels.push(channel);
    portId += 1;
    send({ kind: "connect", portId, ports: [channel.port2] });
    return Object.assign(channel.port1, { portId });
  };
  return { send, decodePort, epoch };
}

type DecodePort = MessagePort & { readonly portId: number };

/** The pool's intent for one request, generation = the frame's id, posted first. */
function intend(port: DecodePort, frame: { message: Record<string, unknown> }): void {
  const { id, index, epoch } = frame.message as { id: number; index: number; epoch: number };
  sendToWorker({ kind: "request", portId: port.portId, generation: id, index, epoch });
}

/** Intend, then post the frame on the decode end, as the pool and a decode worker do. */
function deliver(port: DecodePort, frame: { message: Record<string, unknown>; transfer: Transferable[] }): void {
  intend(port, frame);
  port.postMessage(frame.message, frame.transfer);
}

/** The F-202 plan's facts table, typed in as literals. A 4 by 2 frame. */
function facts(content: bigint, voi: boolean, kind = 0): ArrayBuffer {
  const buffer = new ArrayBuffer(76);
  const view = new DataView(buffer);
  view.setUint32(0, kind, true);
  view.setUint32(4, 4, true);
  view.setUint32(8, 2, true);
  view.setUint32(12, 2, true);
  view.setUint32(16, 4 * 2 * (kind === 0 ? 4 : 12), true);
  view.setFloat32(20, voi || kind === 1 ? 0 : 40, true);
  view.setFloat32(24, voi || kind === 1 ? 0 : 400, true);
  view.setUint32(36, voi ? 5 : kind === 1 ? 1 : 0, true);
  view.setBigUint64(52, content, true);
  view.setBigUint64(60, 1n, true);
  view.setUint32(68, 1, true);
  return buffer;
}

/** AC6's 8-bit item: first mapped -2, data [0, 85, 170, 255]. */
function voiWire(): ArrayBuffer {
  const buffer = new ArrayBuffer(32);
  const view = new DataView(buffer);
  view.setUint32(0, 4, true);
  view.setInt32(4, -2, true);
  view.setUint32(8, 8, true);
  view.setUint32(12, 4, true);
  [0, 85, 170, 255].forEach((value, i) => view.setFloat32(16 + i * 4, value, true));
  return buffer;
}

function frameMessage(
  id: number,
  index: number,
  epoch: number,
  content: bigint,
  options: { voi?: boolean; rowStep?: number; columnStep?: number; kind?: number; format?: "f32" | "u16" } = {},
): { message: Record<string, unknown>; transfer: Transferable[] } {
  const kind = options.kind ?? 0;
  const format = options.format ?? "f32";
  const wire = 4 * 2 * (kind === 0 ? 4 : 12);
  const buffer = new ArrayBuffer(format === "u16" ? wire / 2 : wire);
  const record = facts(content, options.voi === true, kind);
  const message: Record<string, unknown> = {
    kind: "frame",
    id,
    generation: id,
    index,
    epoch,
    frameId: id,
    buffer,
    meta: { series: 1, instance: 1, frame: index, bytes: buffer.byteLength },
    sampleFormat: format,
    facts: record,
    aspect: {
      rowStep: options.rowStep ?? 1,
      columnStep: options.columnStep ?? 1,
      source: 1,
      status: 0,
      sourceFrame: 0,
      duplicates: 0,
    },
  };
  const transfer: Transferable[] = [buffer, record];
  if (options.voi === true) {
    const wire = voiWire();
    message.voiLut = wire;
    transfer.push(wire);
  }
  return { message, transfer };
}

function names(fake: FakeRender): string[] {
  return fake.calls.map((call) => call.name);
}

describe("F-300 AC10, one frame's VOI LUT never draws another", () => {
  it("installs A's item after A's commit, and names B with enable 0 before B publishes", async () => {
    const fake = fakeRender();
    const { decodePort, epoch } = await boot(fake);
    const port = decodePort();
    const a = frameMessage(1, 0, epoch, 0xaan, { voi: true });
    deliver(port, a);
    expect((await reply("presented", 1)).ok).toBe(true);
    const b = frameMessage(2, 1, epoch, 0xbbn);
    deliver(port, b);
    expect((await reply("presented", 2)).ok).toBe(true);

    const order = names(fake).filter((name) =>
      ["commit_cached_frame", "accept_voi_lut", "publishCpuCanvas"].includes(name),
    );
    expect(order).toEqual([
      "commit_cached_frame",
      "accept_voi_lut",
      "publishCpuCanvas",
      "commit_cached_frame",
      "accept_voi_lut",
      "publishCpuCanvas",
    ]);
    const accepts = fake.calls.filter((call) => call.name === "accept_voi_lut");
    // A: the wire's ticket and length, enable 1, A's own index, epoch, content.
    expect(accepts[0]?.args.slice(1)).toEqual([32, 1, 0, epoch, 0xaan]);
    expect(accepts[0]?.args[0]).not.toBe(0);
    // B: no slot, enable 0, B's own identity.
    expect(accepts[1]?.args).toEqual([0, 0, 0, 1, epoch, 0xbbn]);
  });

  it("re-applies nothing itself on a resident show of a frame with no table, the session owns it", async () => {
    const fake = fakeRender();
    const { send, decodePort, epoch } = await boot(fake);
    const port = decodePort();
    const a = frameMessage(1, 0, epoch, 0xaan, { voi: true });
    deliver(port, a);
    await reply("presented", 1);
    const b = frameMessage(2, 1, epoch, 0xbbn);
    deliver(port, b);
    await reply("presented", 2);
    send({ kind: "show", id: 3, index: 0 });
    expect((await reply("shown", 3)).resident).toBe(true);
    const before = fake.calls.filter((call) => call.name === "accept_voi_lut").length;
    send({ kind: "show", id: 4, index: 1 });
    expect((await reply("shown", 4)).resident).toBe(true);
    expect(names(fake)).toContain("show_resident");
    expect(fake.calls.filter((call) => call.name === "accept_voi_lut")).toHaveLength(before);
  });

  it("F-301: re-applies a frame's own kept VOI LUT wire on its resident show, enable 1 naming it", async () => {
    // A first prefetch of a non-resident frame caches it with no table, so
    // the wire the frame arrived with is applied at its show. A re-cache of
    // a resident entry with the same content id and extent keeps its table,
    // and the session answers an identical item as a no-op.
    const fake = fakeRender();
    const { send, decodePort, epoch } = await boot(fake);
    const port = decodePort();
    deliver(port, frameMessage(1, 0, epoch, 0xaan, { voi: true }));
    await reply("presented", 1);
    deliver(port, frameMessage(2, 1, epoch, 0xbbn));
    await reply("presented", 2);
    const before = fake.calls.filter((call) => call.name === "accept_voi_lut").length;
    send({ kind: "show", id: 3, index: 0 });
    expect((await reply("shown", 3)).resident).toBe(true);
    const accepts = fake.calls.filter((call) => call.name === "accept_voi_lut");
    expect(accepts).toHaveLength(before + 1);
    expect(accepts.at(-1)?.args.slice(1)).toEqual([32, 1, 0, epoch, 0xaan]);
  });

  it("refuses only a window batch under the item, and pan and zoom still apply", async () => {
    const fake = fakeRender();
    const { send, decodePort, epoch } = await boot(fake);
    const port = decodePort();
    const a = frameMessage(1, 0, epoch, 0xaan, { voi: true });
    deliver(port, a);
    await reply("presented", 1);
    const { packCommands } = await import("./commands.js");
    const windowBatch = packCommands(1, [{ kind: "SetWindow", centre: 40, width: 400, function: "linear" }]);
    send({ kind: "commands", id: 3, buffer: windowBatch.buffer });
    expect((await reply("refused", 3)).code).toBe("CommitRefused");
    const panZoom = packCommands(1, [
      { kind: "Pan", x: 3, y: 4 },
      { kind: "Zoom", factor: 2 },
    ]);
    send({ kind: "commands", id: 4, buffer: panZoom.buffer });
    expect((await reply("applied", 4)).ok).toBe(true);
  });
});

describe("F-300 AC22, the display aspect record reaches the aspect transaction", () => {
  it("applies Pixel Spacing 2\\1's record through apply_frame_commands_with_aspect", async () => {
    const fake = fakeRender();
    const { decodePort, epoch } = await boot(fake);
    const port = decodePort();
    const frame = frameMessage(1, 0, epoch, 0x21n, { rowStep: 2, columnStep: 1 });
    deliver(port, frame);
    expect((await reply("presented", 1)).ok).toBe(true);
    const aspect = fake.calls.find((call) => call.name === "apply_frame_commands_with_aspect");
    // index, epoch, content, columns, rows, row step, column step.
    expect(aspect?.args.slice(2)).toEqual([0, epoch, 0x21n, 4, 2, 2, 1]);
  });

  it("passes a square-pixel record unchanged", async () => {
    const fake = fakeRender();
    const { decodePort, epoch } = await boot(fake);
    const port = decodePort();
    const frame = frameMessage(1, 0, epoch, 0x11n);
    deliver(port, frame);
    await reply("presented", 1);
    const aspect = fake.calls.find((call) => call.name === "apply_frame_commands_with_aspect");
    expect(aspect?.args.slice(7)).toEqual([1, 1]);
  });

  it("publishes an RGB frame through publishCpuColor(1) with no window", async () => {
    const fake = fakeRender();
    const { decodePort, epoch } = await boot(fake);
    const port = decodePort();
    const frame = frameMessage(1, 0, epoch, 0x33n, { kind: 1 });
    deliver(port, frame);
    expect((await reply("presented", 1)).ok).toBe(true);
    expect(fake.calls.find((call) => call.name === "publishCpuColor")?.args).toEqual([1]);
  });

  it("drops a frame of an older stack epoch whole", async () => {
    const fake = fakeRender();
    const { decodePort, epoch } = await boot(fake);
    const port = decodePort();
    const frame = frameMessage(1, 0, epoch + 1, 0x11n);
    deliver(port, frame);
    expect((await reply("presented", 1)).code).toBe("stale");
    expect(names(fake)).not.toContain("commit_cached_frame");
  });
});

describe("F-300 AC16, the render worker outlives a decode worker's trap", () => {
  it("keeps its last frame, and a respawned decode worker's port draws again", async () => {
    const fake = fakeRender();
    const { decodePort, epoch } = await boot(fake);
    const first = decodePort();
    const a = frameMessage(1, 0, epoch, 0xaan);
    deliver(first, a);
    await reply("presented", 1);
    // The trapped decode worker posts nothing more on its port. The render
    // worker draws nothing, clears nothing, and stays healthy.
    first.close();
    const published = names(fake).filter((name) => name === "publishCpuCanvas").length;
    expect(replies.some((r) => r.kind === "trap")).toBe(false);
    const respawned = decodePort();
    const b = frameMessage(2, 1, epoch, 0xbbn);
    deliver(respawned, b);
    expect((await reply("presented", 2)).ok).toBe(true);
    expect(names(fake).filter((name) => name === "publishCpuCanvas")).toHaveLength(published + 1);
  });

  it("poisons itself on its own trap and calls no export afterwards", async () => {
    const fake = fakeRender();
    const { send, decodePort, epoch } = await boot(fake);
    fake.trapOnPublish = true;
    const port = decodePort();
    const a = frameMessage(1, 0, epoch, 0xaan);
    deliver(port, a);
    await vi.waitFor(() => expect(replies.some((r) => r.kind === "trap")).toBe(true));
    const calls = fake.calls.length;
    send({ kind: "show", id: 5, index: 0 });
    await vi.waitFor(() => expect(replies.filter((r) => r.kind === "trap")).toHaveLength(2));
    expect(fake.calls).toHaveLength(calls);
  });
});

describe("F-300 review pass 1 D3, only a port's newest request presents", () => {
  it("drops an older request's frame for the same index the newer request names", async () => {
    const fake = fakeRender();
    const { decodePort, epoch } = await boot(fake, 3);
    const port = decodePort();
    const older = frameMessage(1, 1, epoch, 0x11n);
    const newer = frameMessage(3, 1, epoch, 0x11n);
    // show(1), show(2), show(1): generations 1 and 3 both name index 1.
    intend(port, older);
    intend(port, newer);
    port.postMessage(older.message, older.transfer);
    expect((await reply("presented", 1)).code).toBe("stale");
    expect(names(fake)).not.toContain("commit_cached_frame");
    port.postMessage(newer.message, newer.transfer);
    expect((await reply("presented", 3)).ok).toBe(true);
  });

  it("superseding a demand leaves a concurrent prefetch admissible", async () => {
    const fake = fakeRender();
    const { send, decodePort, epoch } = await boot(fake, 5);
    const port = decodePort();
    const cached = frameMessage(1, 4, epoch, 0x14n);
    cached.message.prefetch = true;
    const pending = frameMessage(2, 2, epoch, 0x12n);
    intend(port, pending);
    send({ kind: "supersede" });
    port.postMessage(pending.message, pending.transfer);
    expect((await reply("presented", 2)).code).toBe("stale");
    port.postMessage(cached.message, cached.transfer);
    expect((await reply("cached", 1)).ok).toBe(true);
    expect(names(fake)).not.toContain("publishCpuCanvas");
    send({ kind: "show", id: 3, index: 4 });
    expect((await reply("shown", 3)).resident).toBe(true);
    expect(names(fake).filter((n) => n === "publishCpuCanvas")).toHaveLength(1);
  });

  it("drops a pending request's frame once a resident show superseded it", async () => {
    const fake = fakeRender();
    const { send, decodePort, epoch } = await boot(fake, 3);
    const port = decodePort();
    deliver(port, frameMessage(1, 0, epoch, 0x10n));
    expect((await reply("presented", 1)).ok).toBe(true);
    const pending = frameMessage(2, 1, epoch, 0x11n);
    intend(port, pending);
    send({ kind: "show", id: 9, index: 0 });
    expect((await reply("shown", 9)).resident).toBe(true);
    port.postMessage(pending.message, pending.transfer);
    expect((await reply("presented", 2)).code).toBe("stale");
  });
});

describe("F-300 review pass 2 S1 and G1, arrival order never decides a draw", () => {
  it("presents a frame that overtook its request, and the late request neither redraws nor refuses it", async () => {
    const fake = fakeRender();
    const { decodePort, epoch } = await boot(fake, 3);
    const port = decodePort();
    const frame = frameMessage(1, 1, epoch, 0x11n);
    port.postMessage(frame.message, frame.transfer);
    expect((await reply("presented", 1)).ok).toBe(true);
    const published = names(fake).filter((name) => name === "publishCpuCanvas").length;
    const before = replies.length;
    intend(port, frame);
    await new Promise((resolve) => setTimeout(resolve, 20));
    expect(replies).toHaveLength(before);
    expect(names(fake).filter((name) => name === "publishCpuCanvas")).toHaveLength(published);
    // The late request did not reopen it: a second copy of that frame is stale.
    const copy = frameMessage(1, 1, epoch, 0x11n);
    port.postMessage(copy.message, copy.transfer);
    await vi.waitFor(() => expect(replies.filter((r) => r.kind === "presented" && r.id === 1)).toHaveLength(2));
    expect(replies.filter((r) => r.kind === "presented" && r.id === 1)[1]?.code).toBe("stale");
    expect(names(fake).filter((name) => name === "publishCpuCanvas")).toHaveLength(published);
  });

  it("presents the frame in the other order too, request first", async () => {
    const fake = fakeRender();
    const { decodePort, epoch } = await boot(fake, 3);
    const port = decodePort();
    deliver(port, frameMessage(1, 1, epoch, 0x11n));
    expect((await reply("presented", 1)).ok).toBe(true);
  });

  it("refuses an older frame once a newer one overtook both requests", async () => {
    const fake = fakeRender();
    const { decodePort, epoch } = await boot(fake, 3);
    const port = decodePort();
    const older = frameMessage(1, 1, epoch, 0x11n);
    const newer = frameMessage(2, 2, epoch, 0x22n);
    port.postMessage(newer.message, newer.transfer);
    expect((await reply("presented", 2)).ok).toBe(true);
    port.postMessage(older.message, older.transfer);
    expect((await reply("presented", 1)).code).toBe("stale");
  });
});

describe("F-300 review pass 2 N1, a respawned decode worker's port replaces the dead one", () => {
  it("closes the slot's old port, so only the new port draws", async () => {
    const fake = fakeRender();
    const { send, epoch } = await boot(fake, 3);
    const old = new MessageChannel();
    const fresh = new MessageChannel();
    channels.push(old, fresh);
    send({ kind: "connect", portId: 40, ports: [old.port2] });
    send({ kind: "connect", portId: 40, ports: [fresh.port2], slot: 0 });
    const stale = Object.assign(old.port1, { portId: 40 });
    const live = Object.assign(fresh.port1, { portId: 40 });
    deliver(stale, frameMessage(1, 0, epoch, 0x10n));
    await new Promise((resolve) => setTimeout(resolve, 30));
    expect(replies.some((r) => r.kind === "presented" && r.id === 1)).toBe(false);
    deliver(live, frameMessage(2, 1, epoch, 0x11n));
    expect((await reply("presented", 2)).ok).toBe(true);
    send({ kind: "connect", portId: 41, ports: [fresh.port2], slot: 0 });
    await vi.waitFor(() => expect(replies.some((r) => r.kind === "refused" && r.code === "InvalidValue")).toBe(true));
  });
});

describe("F-300 review pass 1, RP1 and RP2, a refused or late frame never draws", () => {
  it("RP1: a refused VOI LUT leaves frame A current, so a Pan publishes nothing naming B", async () => {
    const fake = fakeRender();
    const { send, decodePort, epoch } = await boot(fake);
    const port = decodePort();
    const a = frameMessage(1, 0, epoch, 0xaan);
    deliver(port, a);
    expect((await reply("presented", 1)).ok).toBe(true);
    fake.voiAnswer = 0;
    const b = frameMessage(2, 1, epoch, 0xbbn, { voi: true });
    deliver(port, b);
    expect((await reply("presented", 2)).code).toBe("voi-lut");
    const before = fake.calls.length;
    const { packCommands } = await import("./commands.js");
    send({ kind: "commands", id: 3, buffer: packCommands(1, [{ kind: "Pan", x: 3, y: 4 }]).buffer });
    await vi.waitFor(() => expect(replies.some((r) => r.id === 3)).toBe(true));
    const after = fake.calls.slice(before);
    expect(after.filter((call) => call.name === "publishCpuCanvas" || call.name === "publishCpuColor")).toHaveLength(
      after.some((call) => call.name === "apply_frame_commands_with_aspect" && call.args[2] === 0) ? 1 : 0,
    );
    for (const call of after.filter((entry) => entry.name === "apply_frame_commands_with_aspect")) {
      expect(call.args[2]).not.toBe(1);
      expect(call.args[4]).not.toBe(0xbbn);
    }
  });

  it("RP2: frame 1 arriving after frame 2 presented is dropped as stale", async () => {
    const fake = fakeRender();
    const { decodePort, epoch } = await boot(fake, 3);
    const port = decodePort();
    const one = frameMessage(1, 1, epoch, 0x11n);
    const two = frameMessage(2, 2, epoch, 0x22n);
    // show(1), then show(2): both requests leave before either frame lands.
    intend(port, one);
    intend(port, two);
    port.postMessage(two.message, two.transfer);
    expect((await reply("presented", 2)).ok).toBe(true);
    const published = names(fake).filter((name) => name === "publishCpuCanvas").length;
    port.postMessage(one.message, one.transfer);
    expect((await reply("presented", 1)).code).toBe("stale");
    expect(names(fake).filter((name) => name === "publishCpuCanvas")).toHaveLength(published);
  });
});

describe("F-301, the render worker's view protocol", () => {
  async function windowBatch(): Promise<ArrayBuffer> {
    const { packCommands } = await import("./commands.js");
    return packCommands(1, [
      { kind: "Zoom", factor: 2 },
      { kind: "Pan", x: 0, y: 0 },
    ]).slice().buffer;
  }

  it("keeps a display posted before any frame and commits the next frame under it, after Fit", async () => {
    const fake = fakeRender();
    const { send, decodePort, epoch } = await boot(fake);
    send({ kind: "display", id: 3, seq: 1, buffer: await windowBatch(), invert: false, window: { center: 10, width: 20, fn: null }, fileLut: true });
    expect((await reply("displayed", 3)).ok).toBe(true);
    expect(names(fake)).not.toContain("publishCpuCanvas");
    deliver(decodePort(), frameMessage(4, 0, epoch, 0xaan));
    expect((await reply("presented", 4)).ok).toBe(true);
    // Fit first, then the caller's batch, the frame's invert, the window.
    expect(fake.batches.at(-1)).toEqual([
      COMMAND_ID.Fit,
      COMMAND_ID.Zoom,
      COMMAND_ID.Pan,
      COMMAND_ID.SetInvert,
      COMMAND_ID.SetWindow,
    ]);
  });

  it("packs SetInvert inverse for MONOCHROME1 exactly when the caller's invert is off, PS3.3 C.7.6.3.1.2", async () => {
    const fake = fakeRender();
    const { send, decodePort, epoch } = await boot(fake);
    const port = decodePort();
    const one = frameMessage(1, 0, epoch, 0xaan);
    // The facts record's invert field, offset 32, reads MONOCHROME1.
    new DataView(one.message.facts as ArrayBuffer).setUint32(32, 1, true);
    deliver(port, one);
    expect((await reply("presented", 1)).ok).toBe(true);
    expect(fake.inverts.at(-1)).toBe(1);
    send({ kind: "display", id: 3, seq: 1, buffer: await windowBatch(), invert: true, window: null, fileLut: true });
    expect((await reply("displayed", 3)).ok).toBe(true);
    expect(fake.inverts.at(-1)).toBe(0);
    // MONOCHROME2 under the same caller invert packs inverse.
    deliver(port, frameMessage(4, 0, epoch, 0xbbn));
    expect((await reply("presented", 4)).ok).toBe(true);
    expect(fake.inverts.at(-1)).toBe(1);
  });

  it("refuses a caller window by name while the file's VOI LUT draws, and publishes nothing", async () => {
    const fake = fakeRender();
    const { send, decodePort, epoch } = await boot(fake);
    deliver(decodePort(), frameMessage(1, 0, epoch, 0xaan, { voi: true }));
    await reply("presented", 1);
    const published = names(fake).filter((name) => name === "publishCpuCanvas").length;
    send({ kind: "display", id: 3, seq: 1, buffer: await windowBatch(), invert: false, window: { center: 10, width: 20, fn: null }, fileLut: true });
    expect(await reply("displayed", 3)).toEqual(
      expect.objectContaining({ ok: false, code: "voi-lut-active" }),
    );
    expect(names(fake).filter((name) => name === "publishCpuCanvas")).toHaveLength(published);
  });

  it("fileLut false drops the LUT with enable 0, then windows the frame with one publish", async () => {
    const fake = fakeRender();
    const { send, decodePort, epoch } = await boot(fake);
    deliver(decodePort(), frameMessage(1, 0, epoch, 0xaan, { voi: true }));
    await reply("presented", 1);
    const published = names(fake).filter((name) => name === "publishCpuCanvas").length;
    send({ kind: "display", id: 3, seq: 1, buffer: await windowBatch(), invert: false, window: { center: 10, width: 20, fn: null }, fileLut: false });
    expect((await reply("displayed", 3)).ok).toBe(true);
    const accepts = fake.calls.filter((call) => call.name === "accept_voi_lut");
    expect(accepts.at(-1)?.args).toEqual([0, 0, 0, 0, epoch, 0xaan]);
    expect(fake.batches.at(-1)).toContain(COMMAND_ID.SetWindow);
    expect(names(fake).filter((name) => name === "publishCpuCanvas")).toHaveLength(published + 1);
  });

  it("caches a prefetched frame without commit or publish, then shows it resident", async () => {
    const fake = fakeRender();
    const { send, decodePort, epoch } = await boot(fake);
    const port = decodePort();
    deliver(port, frameMessage(1, 0, epoch, 0xaan));
    await reply("presented", 1);
    const before = names(fake);
    const cached = frameMessage(2, 1, epoch, 0xbbn, { voi: true });
    cached.message.prefetch = true;
    port.postMessage(cached.message, cached.transfer);
    expect((await reply("cached", 2)).ok).toBe(true);
    const after = names(fake).slice(before.length);
    expect(after).toContain("cache_frame");
    expect(after).not.toContain("commit_cached_frame");
    expect(after).not.toContain("publishCpuCanvas");
    expect(after).not.toContain("accept_voi_lut");
    send({ kind: "show", id: 3, index: 1 });
    expect((await reply("shown", 3)).resident).toBe(true);
    // The kept wire installs at the show, enable 1 naming frame 1.
    expect(fake.calls.filter((call) => call.name === "accept_voi_lut").at(-1)?.args.slice(1)).toEqual([
      32,
      1,
      1,
      epoch,
      0xbbn,
    ]);
  });

  it("refuses a prefetched frame of an older epoch as stale and keeps nothing", async () => {
    const fake = fakeRender();
    const { decodePort, epoch } = await boot(fake);
    const port = decodePort();
    const old = frameMessage(1, 1, epoch + 1, 0xbbn);
    old.message.prefetch = true;
    port.postMessage(old.message, old.transfer);
    expect((await reply("cached", 1)).code).toBe("stale");
    expect(names(fake)).not.toContain("cache_frame");
  });

  it("status reports the render module's linear memory in bytes, AC25's memory half", async () => {
    const fake = fakeRender();
    const { send } = await boot(fake);
    send({ kind: "status", id: 9 });
    // The fake's memory is WebAssembly.Memory({ initial: 2 }), two 64 KiB pages.
    expect((await reply("status", 9)).memoryBytes).toBe(131072);
  });

  it("turns colour invert on at bind, before any frame draws", async () => {
    const fake = fakeRender();
    await boot(fake);
    const call = fake.calls.find((entry) => entry.name === "set_colour_invert");
    // boot awaits the bind's ready, so the call ran inside the bind.
    expect(call?.args).toEqual([1]);
  });

  it("clear empties the canvas, releases the stack's series and makes the old epoch stale", async () => {
    const fake = fakeRender();
    const { send, decodePort, epoch } = await boot(fake);
    const port = decodePort();
    deliver(port, frameMessage(1, 0, epoch, 0xaan));
    await reply("presented", 1);
    send({ kind: "clear", id: 3 });
    expect((await reply("cleared", 3)).ok).toBe(true);
    expect(names(fake)).toContain("clearCpuCanvas");
    expect(fake.calls.find((call) => call.name === "release_series")?.args).toEqual([1n]);
    deliver(port, frameMessage(4, 1, epoch, 0xbbn));
    expect((await reply("presented", 4)).code).toBe("stale");
  });

  it("posts one drained ring batch per flush however many publishes armed it", async () => {
    const fake = fakeRender();
    const { send, decodePort, epoch } = await boot(fake);
    deliver(decodePort(), frameMessage(1, 0, epoch, 0xaan));
    await reply("presented", 1);
    // Let the present's own flush run against the empty ring.
    await new Promise((resolve) => setTimeout(resolve, 40));
    const ring = new Uint8Array(16 + 48);
    new DataView(ring.buffer).setUint32(0, 1, true);
    fake.ring = ring;
    const publishes = names(fake).filter((name) => name === "publishCpuCanvas").length;
    send({ kind: "display", id: 3, seq: 1, buffer: await windowBatch(), invert: false, window: null, fileLut: true });
    send({ kind: "display", id: 4, seq: 2, buffer: await windowBatch(), invert: false, window: null, fileLut: true });
    expect((await reply("displayed", 4)).ok).toBe(true);
    expect(names(fake).filter((name) => name === "publishCpuCanvas")).toHaveLength(publishes + 2);
    await vi.waitFor(() => expect(replies.some((r) => r.kind === "events")).toBe(true));
    await new Promise((resolve) => setTimeout(resolve, 40));
    expect(replies.filter((r) => r.kind === "events")).toHaveLength(1);
  });
});

describe("F-302 AC5, the render worker's release messages", () => {
  it("release-frame releases the view's key, answers the count, and keeps the frame on screen drawn", async () => {
    const fake = fakeRender();
    const { send, decodePort, epoch } = await boot(fake, 3);
    const port = decodePort();
    deliver(port, frameMessage(1, 0, epoch, 0xaan));
    await reply("presented", 1);
    deliver(port, frameMessage(2, 1, epoch, 0xbbn));
    await reply("presented", 2);
    send({ kind: "release-frame", id: 3, series: 1n, instance: 1, frame: 0 });
    expect(await reply("released", 3)).toEqual({ kind: "released", id: 3, ok: true, count: 1 });
    expect(fake.calls.filter((call) => call.name === "release_frame").map((call) => call.args)).toEqual([[1n, 1, 0]]);
    send({ kind: "release-frame", id: 4, series: 1n, instance: 1, frame: 0 });
    expect((await reply("released", 4)).count).toBe(0);
    send({ kind: "show", id: 5, index: 0 });
    expect((await reply("shown", 5)).resident).toBe(false);
    // Frame 1 is on screen. Releasing it leaves it drawn: a resize republishes it.
    send({ kind: "release-frame", id: 6, series: 1n, instance: 1, frame: 1 });
    expect((await reply("released", 6)).count).toBe(1);
    const publishes = names(fake).filter((name) => name === "publishCpuCanvas").length;
    send({ kind: "resize", id: 7, width: 300, height: 100, dpr: 1 });
    expect((await reply("resized", 7)).ok).toBe(true);
    expect(names(fake).filter((name) => name === "publishCpuCanvas")).toHaveLength(publishes + 1);
  });

  it("refuses a malformed release-frame before any export call", async () => {
    const fake = fakeRender();
    const { send } = await boot(fake);
    send({ kind: "release-frame", id: 3, series: 1n, instance: 1, frame: 0, index: 0 });
    expect(await reply("refused", 3)).toEqual(expect.objectContaining({ code: "UnknownOption" }));
    send({ kind: "release-frame", id: 4, series: 1, instance: 1, frame: 0 });
    expect(await reply("refused", 4)).toEqual(expect.objectContaining({ code: "InvalidValue" }));
    expect(names(fake)).not.toContain("release_frame");
  });

  it("release releases every series of every stack installed, then only the current stack's", async () => {
    const fake = fakeRender();
    const { send, decodePort, epoch } = await boot(fake);
    const port = decodePort();
    deliver(port, frameMessage(1, 0, epoch, 0xaan));
    await reply("presented", 1);
    send({ kind: "stack", id: 3, keys: [{ series: 2n, instance: 1, frame: 0 }] });
    const next = (await reply("stack", 3)).epoch ?? 0;
    deliver(port, frameMessage(4, 0, next, 0xbbn));
    await reply("presented", 4);
    send({ kind: "release", id: 5 });
    // The fake answers 1 per series.
    expect(await reply("released", 5)).toEqual({ kind: "released", id: 5, ok: true, count: 2 });
    expect(fake.calls.filter((call) => call.name === "release_series").map((call) => call.args)).toEqual([[1n], [2n]]);
    expect(names(fake)).not.toContain("clearCpuCanvas");
    send({ kind: "show", id: 6, index: 0 });
    expect((await reply("shown", 6)).resident).toBe(false);
    // N1: an older stack's frame is refused stale, so only the current
    // stack's series is released by the next release.
    send({ kind: "release", id: 7 });
    expect((await reply("released", 7)).count).toBe(1);
    expect(fake.calls.filter((call) => call.name === "release_series").map((call) => call.args)).toEqual([[1n], [2n], [2n]]);
  });

  it("S3: release-frame forgets the worker's kept index, and only that frame of the series", async () => {
    const fake = fakeRender();
    fake.releaseKeeps = true;
    const { send, decodePort, epoch } = await boot(fake, 3);
    const port = decodePort();
    // One series, frames 0 and 1: a multiframe file.
    deliver(port, frameMessage(1, 0, epoch, 0xaan));
    await reply("presented", 1);
    deliver(port, frameMessage(2, 1, epoch, 0xbbn));
    await reply("presented", 2);
    deliver(port, frameMessage(3, 2, epoch, 0xccn));
    await reply("presented", 3);
    send({ kind: "release-frame", id: 4, series: 1n, instance: 1, frame: 0 });
    expect((await reply("released", 4)).count).toBe(1);
    // The session still holds frame 0 here, so only the kept map answers.
    send({ kind: "show", id: 5, index: 0 });
    expect((await reply("shown", 5)).resident).toBe(false);
    send({ kind: "show", id: 6, index: 1 });
    expect((await reply("shown", 6)).resident).toBe(true);
  });

  it("S3: release forgets every kept frame of the worker", async () => {
    const fake = fakeRender();
    fake.releaseKeeps = true;
    const { send, decodePort, epoch } = await boot(fake, 3);
    const port = decodePort();
    deliver(port, frameMessage(1, 0, epoch, 0xaan));
    await reply("presented", 1);
    deliver(port, frameMessage(2, 1, epoch, 0xbbn));
    await reply("presented", 2);
    send({ kind: "release", id: 3 });
    expect((await reply("released", 3)).ok).toBe(true);
    send({ kind: "show", id: 4, index: 0 });
    expect((await reply("shown", 4)).resident).toBe(false);
  });

  for (const message of [
    { kind: "release-frame", id: 9, series: 1n, instance: 1, frame: 0 },
    { kind: "release", id: 9 },
  ]) {
    it(`S1: ${message.kind} drains the ring, so its cache events leave without a publish`, async () => {
      const fake = fakeRender();
      const { send, decodePort, epoch } = await boot(fake);
      deliver(decodePort(), frameMessage(1, 0, epoch, 0xaan));
      await reply("presented", 1);
      // Let the present's own flush run against the empty ring.
      await new Promise((resolve) => setTimeout(resolve, 40));
      const before = replies.filter((r) => r.kind === "events").length;
      const ring = new Uint8Array(16 + 48);
      new DataView(ring.buffer).setUint32(0, 1, true);
      fake.ring = ring;
      send(message);
      await reply("released", 9);
      await vi.waitFor(() => expect(replies.filter((r) => r.kind === "events").length).toBe(before + 1));
      const at = replies.findIndex((r) => r.kind === "released");
      expect(replies.slice(at).some((r) => r.kind === "events")).toBe(true);
    });
  }
});

/**
 * F-325. A u16 frame's route through this worker.
 *
 * The form is named by the message and never inferred from the length: the
 * expected wire length is the facts record's f32 length halved, so a u16
 * frame carrying the f32 length is refused rather than read as words. A
 * shown u16 frame commits through `commit_cached_frame_u16` and a prefetched
 * one caches through `cache_frame_u16`; the f32 exports are never called.
 */
describe("F-328, PET sampling belongs to the presented frame", () => {
  it("keeps prefetch inert, then fits the opt-in PT frame at CSS resolution", async () => {
    const fake = fakeRender();
    const { send, decodePort, epoch } = await boot(fake, 2, { dpr: 2, petInterpolation: "linear" });
    const port = decodePort();
    deliver(port, frameMessage(1, 0, epoch, 0xaan));
    expect((await reply("presented", 1)).ok).toBe(true);
    const cached = frameMessage(2, 1, epoch, 0xbbn);
    cached.message.prefetch = true;
    cached.message.pet = true;
    port.postMessage(cached.message, cached.transfer);
    expect((await reply("cached", 2)).ok).toBe(true);
    expect(names(fake)).not.toContain("resizeCpuCanvas");
    expect(names(fake)).not.toContain("setCpuInterpolation");

    send({ kind: "show", id: 3, index: 1 });
    expect((await reply("shown", 3)).resident).toBe(true);
    expect(fake.calls.filter(({ name }) => name === "setCpuInterpolation").at(-1)?.args).toEqual([1]);
    expect(fake.calls.filter(({ name }) => name === "resizeCpuCanvas").at(-1)?.args).toEqual([200, 100, 1]);

    send({ kind: "resize", id: 4, width: 220, height: 120, dpr: 2 });
    expect((await reply("resized", 4)).ok).toBe(true);
    expect(fake.calls.filter(({ name }) => name === "resizeCpuCanvas").at(-1)?.args).toEqual([220, 120, 1]);
    send({ kind: "show", id: 5, index: 0 });
    expect((await reply("shown", 5)).resident).toBe(true);
    expect(fake.calls.filter(({ name }) => name === "setCpuInterpolation").at(-1)?.args).toEqual([0]);
    expect(fake.calls.filter(({ name }) => name === "resizeCpuCanvas").at(-1)?.args).toEqual([220, 120, 2]);
  });

  it("accepts PT without changing the default sampler or raster DPR", async () => {
    const fake = fakeRender();
    const { decodePort, epoch } = await boot(fake, 2, { dpr: 2 });
    const pt = frameMessage(1, 0, epoch, 0xaan);
    pt.message.pet = true;
    deliver(decodePort(), pt);
    expect((await reply("presented", 1)).ok).toBe(true);
    expect(names(fake)).not.toContain("setCpuInterpolation");
    expect(names(fake)).not.toContain("resizeCpuCanvas");
  });

  it("rejects a malformed PT marker and keeps a later valid prefetch admissible", async () => {
    const fake = fakeRender();
    const { send, decodePort, epoch } = await boot(fake, 2, { dpr: 2, petInterpolation: "linear" });
    const port = decodePort();
    const invalid = frameMessage(1, 1, epoch, 0xbbn);
    invalid.message.prefetch = true;
    invalid.message.pet = "true";
    port.postMessage(invalid.message, invalid.transfer);
    expect(await reply("cached", 1)).toMatchObject({ ok: false, code: "attribute" });
    expect(names(fake)).not.toContain("cache_frame");
    const valid = frameMessage(2, 1, epoch, 0xbbn);
    valid.message.prefetch = true;
    valid.message.pet = true;
    port.postMessage(valid.message, valid.transfer);
    expect((await reply("cached", 2)).ok).toBe(true);
    send({ kind: "show", id: 3, index: 1 });
    expect((await reply("shown", 3)).resident).toBe(true);
    expect(fake.calls.filter(({ name }) => name === "setCpuInterpolation").at(-1)?.args).toEqual([1]);
  });

  it("refuses a resize without publishing and retries the current PT frame", async () => {
    const fake = fakeRender();
    const { send, decodePort, epoch } = await boot(fake, 2, { dpr: 2, petInterpolation: "linear" });
    const pt = frameMessage(1, 0, epoch, 0xaan);
    pt.message.pet = true;
    deliver(decodePort(), pt);
    expect((await reply("presented", 1)).ok).toBe(true);
    const publications = names(fake).filter((name) => name === "publishCpuCanvas").length;
    fake.refuseResize = true;
    send({ kind: "resize", id: 2, width: 220, height: 120, dpr: 2 });
    expect(await reply("refused", 2)).not.toHaveProperty("state");
    expect(names(fake).filter((name) => name === "publishCpuCanvas")).toHaveLength(publications);
    fake.refuseResize = false;
    send({ kind: "resize", id: 3, width: 220, height: 120, dpr: 2 });
    expect((await reply("resized", 3)).ok).toBe(true);
    expect(fake.calls.filter(({ name }) => name === "resizeCpuCanvas").at(-1)?.args).toEqual([220, 120, 1]);
    expect(names(fake).filter((name) => name === "publishCpuCanvas")).toHaveLength(publications + 1);
  });

  it("restores the visible CT when publishing the next PT frame fails after resizing", async () => {
    const fake = fakeRender();
    fake.enforceAdoptedIdentity = true;
    const { send, decodePort, epoch } = await boot(fake, 2, { dpr: 2, petInterpolation: "linear" });
    const port = decodePort();
    deliver(port, frameMessage(1, 0, epoch, 0xaan));
    expect((await reply("presented", 1)).ok).toBe(true);
    fake.refuseNextPublish = true;
    const pt = frameMessage(2, 1, epoch, 0xbbn);
    pt.message.pet = true;
    deliver(port, pt);
    expect((await reply("presented", 2)).ok).toBe(false);
    expect(fake.calls.filter(({ name }) => name === "show_resident").at(-1)?.args).toEqual([0, epoch, 0xaan, 4, 2]);
    expect(fake.calls.filter(({ name }) => name === "resizeCpuCanvas").map(({ args }) => args)).toEqual([
      [200, 100, 1],
      [200, 100, 2],
    ]);
    expect(fake.calls.filter(({ name }) => name === "setCpuInterpolation").map(({ args }) => args)).toEqual([[1], [0]]);
    send({ kind: "resize", id: 3, width: 220, height: 120, dpr: 2 });
    expect((await reply("resized", 3)).ok).toBe(true);
    const retry = frameMessage(4, 1, epoch, 0xbbn);
    retry.message.pet = true;
    deliver(port, retry);
    expect((await reply("presented", 4)).ok).toBe(true);
  });

  it("returns the recovered frame identity after a retryable resize publication failure", async () => {
    const fake = fakeRender();
    const { send, decodePort, epoch } = await boot(fake, 2, { dpr: 2, petInterpolation: "linear" });
    const pt = frameMessage(1, 0, epoch, 0xaan);
    pt.message.pet = true;
    deliver(decodePort(), pt);
    expect((await reply("presented", 1)).ok).toBe(true);
    fake.refuseNextPublish = true;
    send({ kind: "resize", id: 2, width: 220, height: 120, dpr: 2 });
    await reply("refused", 2);
    expect(replies.some(({ kind }) => kind === "presentation-lost")).toBe(true);
    send({ kind: "resize", id: 3, width: 220, height: 120, dpr: 2 });
    expect((await reply("resized", 3)).ok).toBe(true);
    expect(replies.find(({ kind }) => kind === "presentation-restored")).toMatchObject({
      ok: true, epoch, index: 0, facts: { content: 0xaan, columns: 4, rows: 2 },
    });
  });

  it("restores identity when a display batch paints the retained frame before a resize retry", async () => {
    const fake = fakeRender();
    const { send, decodePort, epoch } = await boot(fake, 2, { dpr: 2, petInterpolation: "linear" });
    const pt = frameMessage(1, 0, epoch, 0xaan);
    pt.message.pet = true;
    deliver(decodePort(), pt);
    expect((await reply("presented", 1)).ok).toBe(true);
    fake.refuseNextPublish = true;
    send({ kind: "resize", id: 2, width: 220, height: 120, dpr: 2 });
    await reply("refused", 2);
    send({ kind: "display", id: 3, seq: 1, buffer: new ArrayBuffer(0), invert: false, window: null, fileLut: true });
    expect((await reply("displayed", 3)).ok).toBe(true);
    expect(replies.find(({ kind }) => kind === "presentation-restored")).toMatchObject({
      epoch, index: 0, seq: 1, facts: { content: 0xaan },
    });
  });

  it("lets a default view retry the newly adopted frame after a recoverable blit error", async () => {
    const fake = fakeRender();
    fake.enforceAdoptedIdentity = true;
    const { send, decodePort, epoch } = await boot(fake);
    const port = decodePort();
    deliver(port, frameMessage(1, 0, epoch, 0xaan));
    expect((await reply("presented", 1)).ok).toBe(true);
    fake.refuseNextPublish = true;
    deliver(port, frameMessage(2, 1, epoch, 0xbbn));
    expect((await reply("presented", 2)).ok).toBe(false);
    send({ kind: "resize", id: 3, width: 220, height: 120, dpr: 2 });
    expect((await reply("resized", 3)).ok).toBe(true);
    expect(fake.calls.filter(({ name }) => name === "apply_frame_commands_with_aspect").at(-1)?.args[2]).toBe(1);
  });

  it("returns to full DPR and colour publication for a PT-marked RGB instance", async () => {
    const fake = fakeRender();
    const { decodePort, epoch } = await boot(fake, 2, { dpr: 2, petInterpolation: "linear" });
    const port = decodePort();
    const pt = frameMessage(1, 0, epoch, 0xaan, { format: "u16" });
    pt.message.pet = true;
    deliver(port, pt);
    expect((await reply("presented", 1)).ok).toBe(true);
    const rgb = frameMessage(2, 1, epoch, 0xbbn, { kind: 1 });
    rgb.message.pet = true;
    deliver(port, rgb);
    expect((await reply("presented", 2)).ok).toBe(true);
    expect(fake.calls.filter(({ name }) => name === "setCpuInterpolation").at(-1)?.args).toEqual([0]);
    expect(fake.calls.filter(({ name }) => name === "resizeCpuCanvas").at(-1)?.args).toEqual([200, 100, 2]);
    expect(names(fake)).toContain("publishCpuColor");
  });
});

describe("F-325, a u16 frame's wire", () => {
  it("commits a shown u16 frame through the u16 export and not the f32 one", async () => {
    const fake = fakeRender();
    const { decodePort, epoch } = await boot(fake);
    deliver(decodePort(), frameMessage(1, 0, epoch, 0xaan, { format: "u16" }));
    expect((await reply("presented", 1)).ok).toBe(true);
    const u16 = fake.calls.filter((call) => call.name === "commit_cached_frame_u16");
    expect(u16).toHaveLength(1);
    // The four numbers, the two stack positions and the content id after
    // the copy: a 4 by 2 mono frame is eight pixels, so eight words.
    expect(u16[0]?.args.slice(1)).toEqual([16, 1, 4, 2, 0, epoch, 0xaan]);
    expect(fake.calls.filter((call) => call.name === "commit_cached_frame")).toHaveLength(0);
  });

  it("caches a prefetched u16 frame through cache_frame_u16", async () => {
    const fake = fakeRender();
    const { decodePort, epoch } = await boot(fake);
    const frame = frameMessage(1, 0, epoch, 0xaan, { format: "u16" });
    frame.message.prefetch = true;
    deliver(decodePort(), frame);
    expect((await reply("cached", 1)).ok).toBe(true);
    const u16 = fake.calls.filter((call) => call.name === "cache_frame_u16");
    expect(u16).toHaveLength(1);
    expect(u16[0]?.args.slice(1)).toEqual([16, 1, 4, 2, 0, epoch, 0xaan]);
    expect(fake.calls.filter((call) => call.name === "cache_frame")).toHaveLength(0);
  });

  it("reports a prefetch the session kept nothing of as not cached", async () => {
    const fake = fakeRender();
    fake.cacheKeepsNothing = true;
    const { decodePort, epoch } = await boot(fake);
    const frame = frameMessage(1, 0, epoch, 0xaan, { format: "u16" });
    frame.message.prefetch = true;
    deliver(decodePort(), frame);
    const cached = await reply("cached", 1);
    expect(cached.ok).toBe(false);
    expect(cached.code).toBe("cache");
    expect(fake.calls.filter((call) => call.name === "cache_frame_u16")).toHaveLength(1);
  });

  it("refuses a u16 frame whose length is the f32 length", async () => {
    const fake = fakeRender();
    const { decodePort, epoch } = await boot(fake);
    const frame = frameMessage(1, 0, epoch, 0xaan, { format: "u16" });
    // The same samples on the f32 wire: sixteen bytes for four pixels.
    frame.message.buffer = new ArrayBuffer(32);
    (frame.message.meta as { bytes: number }).bytes = 32;
    frame.transfer[0] = frame.message.buffer as ArrayBuffer;
    deliver(decodePort(), frame);
    const answer = await reply("presented", 1);
    expect(answer.ok).toBe(false);
    expect(answer.code).toBe("attribute");
    expect(fake.calls.filter((call) => call.name === "commit_cached_frame_u16")).toHaveLength(0);
    expect(fake.calls.filter((call) => call.name === "commit_cached_frame")).toHaveLength(0);
  });

  it("refuses a u16 frame whose buffer and meta disagree", async () => {
    const fake = fakeRender();
    const { decodePort, epoch } = await boot(fake);
    const frame = frameMessage(1, 0, epoch, 0xaan, { format: "u16" });
    frame.message.buffer = new ArrayBuffer(6);
    frame.transfer[0] = frame.message.buffer as ArrayBuffer;
    // meta.bytes names the right wire length, the buffer does not carry it.
    deliver(decodePort(), frame);
    const answer = await reply("presented", 1);
    expect(answer.ok).toBe(false);
    expect(answer.code).toBe("attribute");
  });

  it("commits a three-samples-per-pixel u16 frame at pixels * 12 / 2 bytes", async () => {
    const fake = fakeRender();
    const { decodePort, epoch } = await boot(fake);
    // A 4 by 2 colour frame: the f32 wire is pixels * 12, the u16 wire is
    // half of it, and both the facts record and meta.bytes name that half.
    const frame = frameMessage(1, 0, epoch, 0xaan, { kind: 1, format: "u16" });
    expect(frame.message.buffer).toBeInstanceOf(ArrayBuffer);
    expect((frame.message.buffer as ArrayBuffer).byteLength).toBe(48);
    deliver(decodePort(), frame);
    expect((await reply("presented", 1)).ok).toBe(true);
    const u16 = fake.calls.filter((call) => call.name === "commit_cached_frame_u16");
    expect(u16).toHaveLength(1);
    expect(u16[0]?.args.slice(1)).toEqual([48, 1, 4, 2, 0, epoch, 0xaan]);
    expect(fake.calls.filter((call) => call.name === "commit_cached_frame")).toHaveLength(0);
    // A colour frame publishes through the colour export.
    expect(names(fake)).toContain("publishCpuColor");
  });

  it("refuses a colour u16 frame carrying the one-sample-per-pixel length", async () => {
    const fake = fakeRender();
    const { decodePort, epoch } = await boot(fake);
    const frame = frameMessage(1, 0, epoch, 0xaan, { kind: 1, format: "u16" });
    // The mono u16 length for the same extent: sixteen bytes, not the
    // forty-eight the facts record's three samples per pixel require.
    frame.message.buffer = new ArrayBuffer(16);
    (frame.message.meta as { bytes: number }).bytes = 16;
    frame.transfer[0] = frame.message.buffer as ArrayBuffer;
    deliver(decodePort(), frame);
    const answer = await reply("presented", 1);
    expect(answer.ok).toBe(false);
    expect(answer.code).toBe("attribute");
    expect(fake.calls.filter((call) => call.name === "commit_cached_frame_u16")).toHaveLength(0);
  });

  it("refuses a prefetched frame with no sampleFormat and caches nothing", async () => {
    const fake = fakeRender();
    const { decodePort, epoch } = await boot(fake);
    const frame = frameMessage(1, 0, epoch, 0xaan);
    frame.message.prefetch = true;
    delete frame.message.sampleFormat;
    deliver(decodePort(), frame);
    const answer = await reply("cached", 1);
    expect(answer.ok).toBe(false);
    expect(answer.code).toBe("attribute");
    expect(fake.calls.filter((call) => call.name === "cache_frame")).toHaveLength(0);
    expect(fake.calls.filter((call) => call.name === "cache_frame_u16")).toHaveLength(0);
  });

  it("refuses a prefetched colour u16 frame carrying the mono length", async () => {
    const fake = fakeRender();
    const { decodePort, epoch } = await boot(fake);
    const frame = frameMessage(1, 0, epoch, 0xaan, { kind: 1, format: "u16" });
    frame.message.prefetch = true;
    frame.message.buffer = new ArrayBuffer(16);
    (frame.message.meta as { bytes: number }).bytes = 16;
    frame.transfer[0] = frame.message.buffer as ArrayBuffer;
    deliver(decodePort(), frame);
    const answer = await reply("cached", 1);
    expect(answer.ok).toBe(false);
    expect(answer.code).toBe("attribute");
    expect(fake.calls.filter((call) => call.name === "cache_frame_u16")).toHaveLength(0);
  });

  // D1. The render worker requires `sampleFormat` and refuses an absent one
  // as `attribute`. Only `bulk.ts` defaults an absent handoff form to f32, so
  // the worker never guesses a form for a frame it receives. A default here
  // would accept this frame and draw it.
  it("refuses a frame with no sampleFormat rather than defaulting it to f32", async () => {
    const fake = fakeRender();
    const { decodePort, epoch } = await boot(fake);
    const frame = frameMessage(1, 0, epoch, 0xaan);
    delete frame.message.sampleFormat;
    deliver(decodePort(), frame);
    const answer = await reply("presented", 1);
    expect(answer.ok).toBe(false);
    expect(answer.code).toBe("attribute");
    expect(fake.calls.filter((call) => call.name === "commit_cached_frame")).toHaveLength(0);
    expect(fake.calls.filter((call) => call.name === "commit_cached_frame_u16")).toHaveLength(0);
  });
});
