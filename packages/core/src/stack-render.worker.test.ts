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
 * slice moves only by `Scroll`, and `configure_stack` answers a fresh epoch.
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
  /** What `accept_voi_lut(enable 1)` answers. */
  voiAnswer: number;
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
  let lutInstalled = false;
  const committed = new Set<number>();
  const fake: FakeRender = { namespace: {}, calls, trapOnPublish: false, voiAnswer: 1 };
  const record = (name: string, args: unknown[]): void => {
    calls.push({ name, args });
  };
  const slot = (len: number): Uint8Array => new Uint8Array(memory.buffer, POINTER, len).slice();
  const apply = (bytes: Uint8Array): number => {
    const list = records(bytes);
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
      committed.add(index);
      lutInstalled = false;
      return 1;
    },
    configure_stack: () => {
      epoch += 1;
      selected = 0;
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
      return apply(slot(args[1] as number));
    },
    copy_state: () => {
      const state = new Uint8Array(VIEWPORT_STATE_BYTES);
      new DataView(state.buffer).setUint32(STATE_SLICE_INDEX_OFFSET, selected, true);
      return state;
    },
    set_frame_budget: () => 1,
    frame_resident: (index: number, presentedEpoch: number) => (presentedEpoch === epoch && committed.has(index) ? 1 : 0),
    show_resident: (...args: unknown[]) => {
      record("show_resident", args);
      return args[1] === epoch && committed.has(args[0] as number) ? 1 : 0;
    },
    release_series: () => 0,
    release_frame: () => 0,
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
    drain_events: () => new Uint8Array(16),
    bindCpuCanvas: (...args: unknown[]) => record("bindCpuCanvas", args),
    resizeCpuCanvas: () => 1,
    publishCpuCanvas: () => {
      record("publishCpuCanvas", []);
      if (fake.trapOnPublish) throw new WebAssembly.RuntimeError("unreachable");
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
async function boot(fake: FakeRender, frames = 2): Promise<{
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
  send({ kind: "bind", id: 1, canvas: { width: 200, height: 100 }, width: 200, height: 100, dpr: 1 });
  expect((await reply("ready", 1)).ok).toBe(true);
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
  options: { voi?: boolean; rowStep?: number; columnStep?: number; kind?: number } = {},
): { message: Record<string, unknown>; transfer: Transferable[] } {
  const kind = options.kind ?? 0;
  const buffer = new ArrayBuffer(4 * 2 * (kind === 0 ? 4 : 12));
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

  it("re-applies nothing itself on a resident show, the session owns the table", async () => {
    const fake = fakeRender();
    const { send, decodePort, epoch } = await boot(fake);
    const port = decodePort();
    const a = frameMessage(1, 0, epoch, 0xaan, { voi: true });
    deliver(port, a);
    await reply("presented", 1);
    const b = frameMessage(2, 1, epoch, 0xbbn);
    deliver(port, b);
    await reply("presented", 2);
    const before = fake.calls.filter((call) => call.name === "accept_voi_lut").length;
    send({ kind: "show", id: 3, index: 0 });
    expect((await reply("shown", 3)).resident).toBe(true);
    expect(names(fake)).toContain("show_resident");
    expect(fake.calls.filter((call) => call.name === "accept_voi_lut")).toHaveLength(before);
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
