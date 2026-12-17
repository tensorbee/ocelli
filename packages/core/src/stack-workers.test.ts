/**
 * The stack workers' main-thread half, F-300 AC17 and AC21, and F-299 AC13.
 *
 * AC21 runs one real decode worker module in a stubbed realm behind the
 * pool's `decodeWorker` factory, with a mocked decode module and real
 * `MessageChannel`s, and two recorded render workers. The frame a view
 * requests must reach that view's render ports and no other.
 */

import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

import { afterEach, describe, expect, it, vi } from "vitest";

import { OcelliError } from "./ocelli-error.js";
import {
  INCUMBENT_PET_WINDOW,
  connectStackRenderWorker,
  openStackDecodePool,
  postStackFetch,
  resolveFrameSource,
  startStackRenderWorker,
  warmStackDecoder,
  type StackWorkerOptions,
} from "./stack-workers.js";

const MODULES = { render: "/pkg/ocelli_wasm.js", decode: "/pkg/decode/ocelli_wasm.js" };
const DECODE_URL = "/test/stub/stack-pool/ocelli_wasm.js";

interface Recorded {
  readonly messages: { data: unknown; transfer: Transferable[] | undefined }[];
  terminated: boolean;
}

function recordedWorker(): Worker & Recorded {
  const recorded: Recorded = { messages: [], terminated: false };
  return Object.assign(recorded, {
    addEventListener() {
      // The pool listens for replies. A recorded worker sends none.
    },
    postMessage(data: unknown, transfer?: Transferable[]) {
      recorded.messages.push({ data, transfer });
    },
    terminate() {
      recorded.terminated = true;
    },
  }) as unknown as Worker & Recorded;
}

function expectCode(run: () => unknown, code: string): void {
  let thrown: unknown = null;
  try {
    run();
  } catch (error) {
    thrown = error;
  }
  expect(thrown).toBeInstanceOf(OcelliError);
  expect((thrown as OcelliError).code).toBe(code);
}

afterEach(() => {
  vi.unstubAllGlobals();
  vi.doUnmock(DECODE_URL);
});

it("refuses on worker construction failure without touching render worker and retries in the same slot", async () => {
  vi.stubGlobal("navigator", { hardwareConcurrency: 4 });
  const workers: (Worker & Recorded)[] = [];
  let failNext = false;
  vi.stubGlobal("Worker", function () {
    if (failNext) {
      failNext = false;
      throw new Error("boom");
    }
    const w = recordedWorker();
    workers.push(w);
    return w;
  });
  const pool = openStackDecodePool({}, { modules: MODULES });
  expect(pool.size).toBe(4);
  expect(workers.length).toBe(1);
  const render = recordedWorker();
  const link = connectStackRenderWorker(pool, render);
  expect(render.messages.length).toBe(1);
  const originalConnect = render.messages[0];
  failNext = true;
  const refusal = await postStackFetch(pool, 2, link, {
    id: 1,
    source: { url: "https://example.test/a", frame: 0 },
    index: 0,
    epoch: 1,
  });
  expect(refusal).toMatchObject({ ok: false, refusal: { code: "aborted" } });
  expect(render.messages.length).toBe(1);
  expect(render.messages[0]).toBe(originalConnect);
  const retry = postStackFetch(pool, 2, link, {
    id: 1,
    source: { url: "https://example.test/a", frame: 0 },
    index: 0,
    epoch: 1,
  });
  expect(render.messages).toHaveLength(3);
  expect(render.messages[2]).toMatchObject({ data: { kind: "request" } });
  expect(render.messages[1]).toMatchObject({ data: { kind: "connect", slot: 2 } });
  expect(workers.length).toBe(2);
  pool.close();
  await expect(retry).resolves.toMatchObject({ ok: false, refusal: { code: "aborted" } });
  expect(workers.every((w) => w.terminated)).toBe(true);
  expect(render.terminated).toBe(false);
});

it("warms stack decoder workers once and skips custom workers", () => {
  const worker = recordedWorker();
  vi.stubGlobal("Worker", function () { return worker; });
  vi.stubGlobal("navigator", { hardwareConcurrency: 4 });

  const pool = openStackDecodePool({}, { modules: MODULES });
  expect(worker.messages).toHaveLength(1);
  expect(worker.messages[0]?.data).toMatchObject({ kind: "start" });

  warmStackDecoder(pool);
  warmStackDecoder(pool);
  expect(worker.messages).toHaveLength(2);
  expect(worker.messages[1]?.data).toEqual({ kind: "warm" });

  pool.close();
  const count = worker.messages.length;
  warmStackDecoder(pool);
  expect(worker.messages).toHaveLength(count);
  expect(worker.terminated).toBe(true);

  const custom = recordedWorker();
  const customPool = openStackDecodePool({}, {
    modules: MODULES,
    decodeWorkers: 1,
    decodeWorker: () => custom,
  });
  warmStackDecoder(customPool);
  expect(custom.messages.some((m) => (m.data as { kind?: string }).kind === "warm")).toBe(false);
  customPool.close();
});

// D2. An explicit `decodeWorkers` count starts every slot eagerly, and the
// stock factory still warms slot 0 once on the first show. Only a custom
// factory is never warmed.
it("warms the stock factory's slot 0 once for an explicit count", () => {
  const workers: (Worker & Recorded)[] = [];
  vi.stubGlobal("Worker", function () {
    const worker = recordedWorker();
    workers.push(worker);
    return worker;
  });
  vi.stubGlobal("navigator", { hardwareConcurrency: 4 });
  const kinds = (worker: Worker & Recorded): unknown[] =>
    worker.messages.map((m) => (m.data as { kind?: string }).kind);

  const pool = openStackDecodePool({}, { modules: MODULES, decodeWorkers: 2 });
  expect(pool.size).toBe(2);
  expect(workers).toHaveLength(2);
  expect(kinds(workers[0] as Worker & Recorded)).toEqual(["start"]);
  expect(kinds(workers[1] as Worker & Recorded)).toEqual(["start"]);

  warmStackDecoder(pool);
  warmStackDecoder(pool);
  expect(kinds(workers[0] as Worker & Recorded)).toEqual(["start", "warm"]);
  expect(kinds(workers[1] as Worker & Recorded)).toEqual(["start"]);
  pool.close();
});

it("refuses on second render connection failure without dispatching a demand and retries in the same slot", async () => {
  vi.stubGlobal("navigator", { hardwareConcurrency: 4 });
  const workers: (Worker & Recorded)[] = [];
  vi.stubGlobal("Worker", function () {
    const w = recordedWorker();
    workers.push(w);
    return w;
  });
  const pool = openStackDecodePool({}, { modules: MODULES });
  expect(pool.size).toBe(4);
  expect(workers.length).toBe(1);
  const fetchesAt = (slot: number) =>
    workers[slot]?.messages.filter((m) => (m.data as { kind: string }).kind === "fetch");
  const render = recordedWorker();
  const renderB = recordedWorker();
  const linkA = connectStackRenderWorker(pool, render);
  const linkB = connectStackRenderWorker(pool, renderB);
  expect(render.messages.length).toBe(1);
  expect(renderB.messages.length).toBe(1);
  const originalConnectA = render.messages[0];
  const originalConnectB = renderB.messages[0];
  const spy = vi.spyOn(renderB, "postMessage").mockImplementationOnce(() => {
    throw new Error("test");
  });
  const refusal = await postStackFetch(pool, 2, linkA, {
    id: 1,
    source: { url: "https://example.test/a", frame: 0 },
    index: 0,
    epoch: 1,
  });
  expect(refusal).toMatchObject({ ok: false, refusal: { code: "aborted" } });
  expect(render.messages.length).toBe(2);
  expect(render.messages[0]).toBe(originalConnectA);
  expect(render.messages[1]).toMatchObject({ data: { kind: "connect", slot: 2 } });
  expect(renderB.messages.length).toBe(1);
  expect(renderB.messages[0]).toBe(originalConnectB);
  expect(workers[1]?.terminated).toBe(true);
  expect(workers.length).toBe(2);
  expect(fetchesAt(1)).toHaveLength(0);
  spy.mockRestore();
  const retry = postStackFetch(pool, 2, linkB, {
    id: 1,
    source: { url: "https://example.test/a", frame: 0 },
    index: 0,
    epoch: 1,
  });
  const demand = postStackFetch(pool, 2, linkA, {
    id: 1,
    source: { url: "https://example.test/a", frame: 0 },
    index: 0,
    epoch: 1,
  });
  expect(render.messages.at(-1)).toMatchObject({ data: { kind: "request", generation: 1 } });
  expect(renderB.messages.at(-1)).toMatchObject({ data: { kind: "request", generation: 1 } });
  expect(render.messages.at(-2)).toMatchObject({ data: { kind: "connect", slot: 2 } });
  expect(renderB.messages.at(-2)).toMatchObject({ data: { kind: "connect", slot: 2 } });
  expect(workers.length).toBe(3);
  expect(fetchesAt(2)).toHaveLength(2);
  pool.close();
  await expect(retry).resolves.toMatchObject({ ok: false, refusal: { code: "aborted" } });
  await expect(demand).resolves.toMatchObject({ ok: false, refusal: { code: "aborted" } });
  expect(workers.every((w) => w.terminated)).toBe(true);
  expect(render.terminated).toBe(false);
  expect(renderB.terminated).toBe(false);
});

describe("F-300 AC17, the pool's options", () => {
  for (const [name, options] of [
    ["decodeWorkers 0", { decodeWorkers: 0 }],
    ["decodeWorkers 5", { decodeWorkers: 5 }],
    ["decodeWorkers 1.5", { decodeWorkers: 1.5 }],
    ["an unknown key", { workers: 2 }],
    ["defaultWindow percentile", { defaultWindow: "percentile" }],
  ] as const) {
    it(`throws for ${name} before any worker starts`, () => {
      let started = 0;
      const decodeWorker = (): Worker => {
        started += 1;
        return recordedWorker();
      };
      expect(() =>
        openStackDecodePool({}, { modules: MODULES, decodeWorker, ...options } as unknown as StackWorkerOptions),
      ).toThrow(OcelliError);
      expect(started).toBe(0);
    });
  }

  it("refuses an unknown module URL key by name", () => {
    expectCode(
      () =>
        openStackDecodePool({}, {
          modules: { ...MODULES, volume: "/v.js" },
          decodeWorker: () => recordedWorker(),
        } as unknown as StackWorkerOptions),
      "UnknownOption",
    );
  });

  it("starts two workers on a 2-core host, each told the auto rule", () => {
    vi.stubGlobal("navigator", { hardwareConcurrency: 2 });
    const workers: (Worker & Recorded)[] = [];
    const pool = openStackDecodePool({}, {
      modules: MODULES,
      decodeWorker: () => {
        const worker = recordedWorker();
        workers.push(worker);
        return worker;
      },
    });
    expect(pool.size).toBe(2);
    expect(workers).toHaveLength(2);
    for (const worker of workers) {
      expect(worker.messages[0]?.data).toEqual({
        kind: "start",
        module: MODULES.decode,
        defaultWindow: "auto",
        fetch: { credentials: "same-origin", headers: {}, cache: "default" },
      });
    }
    pool.close();
    expect(workers.every((worker) => worker.terminated)).toBe(true);
  });

  it("caps the default at 4 on a 16-core host, below MAX_DECODE_WORKERS", () => {
    vi.stubGlobal("navigator", { hardwareConcurrency: 16 });
    const pool = openStackDecodePool({}, { modules: MODULES, decodeWorker: () => recordedWorker() });
    expect(pool.size).toBe(4);
    pool.close();
  });

  it("passes the range rule through when the caller names it", () => {
    const worker = recordedWorker();
    const pool = openStackDecodePool({}, {
      modules: MODULES,
      decodeWorkers: 1,
      defaultWindow: "range",
      decodeWorker: () => worker,
    });
    expect((worker.messages[0]?.data as { defaultWindow: string }).defaultWindow).toBe("range");
    pool.close();
  });

  it("starts a render worker with the pool's render URL", () => {
    const pool = openStackDecodePool({}, { modules: MODULES, decodeWorkers: 1, decodeWorker: () => recordedWorker() });
    const render = recordedWorker();
    expect(startStackRenderWorker(pool, () => render)).toBe(render);
    expect(render.messages[0]?.data).toEqual({ kind: "start", module: MODULES.render });
    pool.close();
    expectCode(() => startStackRenderWorker(pool, () => recordedWorker()), "InvalidOptions");
  });
});

describe("F-303 AC13, the ptWindow option", () => {
  const rule = { upper: 0.995, sampleTarget: 200_000, minCount: 10 };
  for (const [name, ptWindow, code] of [
    ["upper 0", { ...rule, upper: 0 }, "InvalidValue"],
    ["upper 1.5", { ...rule, upper: 1.5 }, "InvalidValue"],
    ["upper NaN", { ...rule, upper: Number.NaN }, "InvalidValue"],
    ["upper Infinity", { ...rule, upper: Number.POSITIVE_INFINITY }, "InvalidValue"],
    ["upper as text", { ...rule, upper: "0.995" }, "InvalidValue"],
    ["sampleTarget 0", { ...rule, sampleTarget: 0 }, "InvalidValue"],
    ["sampleTarget 2.5", { ...rule, sampleTarget: 2.5 }, "InvalidValue"],
    ["sampleTarget 2^32", { ...rule, sampleTarget: 2 ** 32 }, "InvalidValue"],
    ["minCount 0", { ...rule, minCount: 0 }, "InvalidValue"],
    ["a missing minCount", { upper: 0.995, sampleTarget: 200_000 }, "InvalidValue"],
    ["an unknown key", { ...rule, lower: 0.01 }, "UnknownOption"],
    ["a number", 0.995, "InvalidOptions"],
  ] as const) {
    it(`throws ${code} for ${name} before any worker starts`, () => {
      let started = 0;
      const decodeWorker = (): Worker => {
        started += 1;
        return recordedWorker();
      };
      expectCode(
        () =>
          openStackDecodePool({}, { modules: MODULES, decodeWorker, ptWindow } as unknown as StackWorkerOptions),
        code,
      );
      expect(started).toBe(0);
    });
  }

  it("admits upper 1, the closed end of (0, 1]", () => {
    const worker = recordedWorker();
    const ptWindow = { ...rule, upper: 1 };
    const pool = openStackDecodePool({}, { modules: MODULES, decodeWorkers: 1, ptWindow, decodeWorker: () => worker });
    expect((worker.messages[0]?.data as { ptWindow: unknown }).ptWindow).toEqual(ptWindow);
    pool.close();
  });

  it("names the incumbent's rule", () => {
    expect(INCUMBENT_PET_WINDOW).toEqual({ upper: 0.995, sampleTarget: 200_000, minCount: 10 });
    expect(Object.isFrozen(INCUMBENT_PET_WINDOW)).toBe(true);
  });

  it("sends the rule whole to every decode worker when it is on", () => {
    const workers: (Worker & Recorded)[] = [];
    const pool = openStackDecodePool({}, {
      modules: MODULES,
      decodeWorkers: 2,
      ptWindow: INCUMBENT_PET_WINDOW,
      decodeWorker: () => {
        const worker = recordedWorker();
        workers.push(worker);
        return worker;
      },
    });
    for (const worker of workers) {
      expect((worker.messages[0]?.data as { ptWindow: unknown }).ptWindow).toEqual(INCUMBENT_PET_WINDOW);
    }
    pool.close();
  });

  it("sends no rule when ptWindow is null, the default off", () => {
    const worker = recordedWorker();
    const pool = openStackDecodePool({}, { modules: MODULES, decodeWorkers: 1, ptWindow: null, decodeWorker: () => worker });
    expect(Object.hasOwn(worker.messages[0]?.data as object, "ptWindow")).toBe(false);
    pool.close();
  });
});

describe("F-299 AC13, fetch options and frame sources", () => {
  it("refuses an unknown StackFetchOptions key and an unknown credentials mode", () => {
    const decodeWorker = (): Worker => recordedWorker();
    expectCode(
      () => openStackDecodePool({}, { modules: MODULES, decodeWorker, fetch: { mode: "cors" } } as unknown as StackWorkerOptions),
      "UnknownOption",
    );
    expectCode(
      () =>
        openStackDecodePool({}, {
          modules: MODULES,
          decodeWorker,
          fetch: { credentials: "always" },
        } as unknown as StackWorkerOptions),
      "InvalidValue",
    );
  });

  it("sends the caller's fetch options whole to every decode worker", () => {
    const worker = recordedWorker();
    const pool = openStackDecodePool({}, {
      modules: MODULES,
      decodeWorkers: 1,
      decodeWorker: () => worker,
      fetch: { credentials: "include", headers: { "x-session": "s" }, cache: "no-store" },
    });
    expect((worker.messages[0]?.data as { fetch: unknown }).fetch).toEqual({
      credentials: "include",
      headers: { "x-session": "s" },
      cache: "no-store",
    });
    pool.close();
  });

  for (const url of ["blob:https://viewer.test/1", "data:application/dicom,DICM", "file:///tmp/a.dcm"]) {
    it(`refuses ${url.split(":")[0]}: before posting`, () => {
      const worker = recordedWorker();
      const pool = openStackDecodePool({}, { modules: MODULES, decodeWorkers: 1, decodeWorker: () => worker });
      const link = connectStackRenderWorker(pool, recordedWorker());
      const before = worker.messages.length;
      expectCode(
        () => postStackFetch(pool, 0, link, { id: 1, source: { url, frame: 0 }, index: 0, epoch: 1 }),
        "InvalidValue",
      );
      expect(worker.messages).toHaveLength(before);
      pool.close();
    });
  }

  for (const frame of [-1, 1.5]) {
    it(`refuses frame ${frame} before posting`, () => {
      expectCode(() => resolveFrameSource({ url: "https://viewer.test/a.dcm", frame }), "InvalidValue");
    });
  }

  it("resolves a relative URL against document.baseURI", () => {
    vi.stubGlobal("document", { baseURI: "https://viewer.test/study/42/" });
    expect(resolveFrameSource({ url: "../files/a/b/c.dcm?view=orig&_cb=7", frame: 1 })).toEqual({
      url: "https://viewer.test/study/files/a/b/c.dcm?view=orig&_cb=7",
      frame: 1,
    });
  });

  it("refuses an unknown FrameSource key", () => {
    expectCode(
      () => resolveFrameSource({ url: "https://viewer.test/a.dcm", frame: 0, index: 2 } as never),
      "UnknownOption",
    );
  });
});

/** A minimal decode module for one real decode worker realm. */
function decodeNamespace(): Record<string, unknown> {
  const memory = new WebAssembly.Memory({ initial: 2 });
  let staged = false;
  return {
    default: async () => ({ memory }),
    panic_record_ptr: () => 0,
    panic_record_len: () => 0,
    alloc: () => 1024,
    bulk_ticket: () => 7,
    release_bulk: () => 1,
    stage_part10: () => {
      staged = true;
      return 1;
    },
    staged_identity: () => "2.25.1\\2.25.2\\2.25.3",
    stage_kind: () => 0,
    stage_modality: () => "MR",
    release_body: () => {
      staged = false;
      return 1;
    },
    decode_staged: () => {
      if (!staged) throw "wrong-uid";
      // The F-202 plan's facts table: a 1 by 1 monochrome frame.
      const view = new DataView(memory.buffer, 4096, 76);
      view.setUint32(0, 0, true);
      view.setUint32(4, 1, true);
      view.setUint32(8, 1, true);
      view.setUint32(12, 1, true);
      view.setUint32(16, 4, true);
      view.setFloat32(20, 0.5, true);
      view.setFloat32(24, 1, true);
      view.setUint32(36, 1, true);
      view.setUint32(68, 1, true);
      const aspect = new DataView(memory.buffer, 2048, 32);
      aspect.setFloat64(0, 1, true);
      aspect.setFloat64(8, 1, true);
      aspect.setUint32(16, 1, true);
      return 4;
    },
    set_window_rules: () => 1,
    sample_ptr: () => 8192,
    sample_u16_ptr: () => 0,
    sample_bytes_u16: () => 0,
    facts_ptr: () => 4096,
    mask_ptr: () => 0,
    mask_len: () => 0,
    voi_lut_ptr: () => 0,
    voi_lut_len: () => 0,
    display_aspect_staged: () => 32,
    display_aspect_ptr: () => 2048,
  };
}

/** Import one real decode worker into a stubbed realm and wrap it as a Worker. */
async function realDecodeWorker(
  posted: unknown[],
  namespace: () => Record<string, unknown> = decodeNamespace,
): Promise<Worker> {
  vi.resetModules();
  vi.doMock(DECODE_URL, () => namespace());
  const listeners: ((event: { data: unknown }) => void)[] = [];
  vi.stubGlobal("self", {
    onmessage: null,
    postMessage: (message: unknown) => {
      posted.push(message);
      for (const listener of listeners) listener({ data: message });
    },
  });
  await import("./stack-decode.worker.js");
  const realm = self as unknown as { onmessage: (event: { data: unknown }) => void };
  return {
    addEventListener(type: string, listener: (event: { data: unknown }) => void) {
      if (type === "message") listeners.push(listener);
    },
    postMessage(data: unknown) {
      // The realm is the worker. A start names the mocked module.
      const message = data as { kind?: string };
      realm.onmessage({ data: message.kind === "start" ? { ...message, module: DECODE_URL } : data });
    },
    terminate() {},
  } as unknown as Worker;
}

/** Collect the frames arriving on a render worker's connected ports. */
function renderPorts(render: Worker & Recorded): { portId: number; frames: unknown[]; ports: MessagePort[] }[] {
  return render.messages
    .map((entry) => entry.data as { kind: string; portId: number; ports: MessagePort[] })
    .filter((data) => data.kind === "connect")
    .map((data) => {
      const frames: unknown[] = [];
      for (const port of data.ports) port.onmessage = (event: MessageEvent) => frames.push(event.data);
      return { portId: data.portId, frames, ports: data.ports };
    });
}

describe("F-300 AC21, one shared pool, frames on the requesting view's ports only", () => {
  it("posts A's frame on A's port, nothing on B's, and never reuses a port id", async () => {
    const posted: unknown[] = [];
    const real = await realDecodeWorker(posted);
    const pool = openStackDecodePool({}, {
      modules: MODULES,
      decodeWorkers: 2,
      decodeWorker: (index) => (index === 0 ? real : recordedWorker()),
    });
    const renderA = recordedWorker();
    const renderB = recordedWorker();
    const linkA = connectStackRenderWorker(pool, renderA);
    const linkB = connectStackRenderWorker(pool, renderB);
    expect(linkA.portId).not.toBe(linkB.portId);
    const [portsA] = renderPorts(renderA);
    const [portsB] = renderPorts(renderB);
    // One port per decode worker of the pool, for each view.
    expect(portsA?.ports).toHaveLength(2);
    expect(portsB?.ports).toHaveLength(2);

    vi.stubGlobal("fetch", async () => new Response("P10"));
    postStackFetch(pool, 0, linkA, {
      id: 1,
      source: { url: "https://viewer.test/files/a.dcm", frame: 0 },
      index: 0,
      epoch: 1,
    });
    await vi.waitFor(() => expect(portsA?.frames).toHaveLength(1));
    await new Promise((resolve) => setTimeout(resolve, 20));
    expect(portsB?.frames).toHaveLength(0);
    expect((portsA?.frames[0] as { id: number }).id).toBe(1);
    expect(posted).toContainEqual(expect.objectContaining({ kind: "fetched", id: 1, ok: true }));

    linkA.disconnect();
    expect(renderA.messages.at(-1)?.data).toEqual({ kind: "disconnect", portId: linkA.portId });
    const linkC = connectStackRenderWorker(pool, recordedWorker());
    expect([linkA.portId, linkB.portId]).not.toContain(linkC.portId);
    for (const entry of [portsA, portsB]) for (const port of entry?.ports ?? []) port.close();
    pool.close();
  });
});

describe("F-300 AC14, the packaged workers stand alone", () => {
  for (const name of ["stack-decode.worker.ts", "stack-render.worker.ts", "stack-workers.ts", "frame-facts.ts"]) {
    it(`${name} imports only relative library modules`, () => {
      const source = readFileSync(fileURLToPath(new URL(`./${name}`, import.meta.url)), "utf8");
      const specifiers = [...source.matchAll(/(?:from|import)\s*\(?\s*"([^"]+)"/g)].map((match) => match[1]);
      expect(specifiers.length).toBeGreaterThan(0);
      for (const specifier of specifiers) expect(specifier).toMatch(/^\.\/[a-z.-]+\.js$/);
      expect(source).not.toContain("@ocelli/wasm\"");
      expect(source).not.toContain("/lib/");
    });
  }
});

/** A render worker that keeps every connected port's frames, later connects included. */
type RenderSink = Worker &
  Recorded & { frames: { portId: number; data: { id: number } }[]; live: Map<number, MessagePort[]> };

function renderSink(): RenderSink {
  const worker = recordedWorker() as RenderSink;
  worker.frames = [];
  worker.live = new Map();
  const post = (worker as unknown as { postMessage: (data: unknown, transfer?: Transferable[]) => void }).postMessage;
  (worker as unknown as { postMessage: (data: unknown, transfer?: Transferable[]) => void }).postMessage = (
    data: unknown,
    transfer?: Transferable[],
  ) => {
    post(data, transfer);
    const message = data as { kind: string; portId: number; ports?: MessagePort[]; slot?: number };
    if (message.kind !== "connect") return;
    for (const port of message.ports ?? []) {
      port.onmessage = (event: MessageEvent) => worker.frames.push({ portId: message.portId, data: event.data });
    }
    // The render worker's rule: a slot connect replaces that slot's port.
    const held = worker.live.get(message.portId) ?? [];
    if (message.slot === undefined) worker.live.set(message.portId, [...(message.ports ?? [])]);
    else held[message.slot] = message.ports?.[0] as MessagePort;
    if (message.slot !== undefined) worker.live.set(message.portId, held);
  };
  return worker;
}

/**
 * Real decode worker realms behind one stubbed `self`. Each call starts a
 * fresh realm with a fresh mocked module, and the newest realm receives the
 * global posts, so a respawn replaces the trapped realm. The first realm's
 * module traps on its first decode.
 */
function decodeRealms(): { start: () => Worker; started: () => number; settled: () => Promise<void> } {
  let started = 0;
  let current: { deliver: (message: unknown) => void } | null = null;
  let chain: Promise<void> = Promise.resolve();
  vi.doMock(DECODE_URL, () => {
    const namespace = realmNamespace(started === 1);
    return namespace;
  });
  vi.stubGlobal("self", { onmessage: null, postMessage: (message: unknown) => current?.deliver(message) });
  const start = (): Worker => {
    started += 1;
    const listeners: ((event: { data: unknown }) => void)[] = [];
    const queued: unknown[] = [];
    let handler: ((event: { data: unknown }) => void) | null = null;
    let dead = false;
    const deliver = (message: unknown): void => {
      if (dead) return;
      setTimeout(() => {
        for (const listener of listeners) listener({ data: message });
      }, 0);
    };
    current = { deliver };
    const send = (data: unknown): void => {
      const message = data as { kind?: string };
      handler?.({ data: message.kind === "start" ? { ...message, module: DECODE_URL } : data });
    };
    chain = chain.then(async () => {
      vi.resetModules();
      await import("./stack-decode.worker.js");
      handler = (self as unknown as { onmessage: (event: { data: unknown }) => void }).onmessage;
      for (const data of queued.splice(0)) send(data);
    });
    return {
      addEventListener: (type: string, listener: (event: { data: unknown }) => void) => {
        if (type === "message") listeners.push(listener);
      },
      removeEventListener: () => undefined,
      postMessage: (data: unknown) => {
        if (dead) return;
        if (handler === null) queued.push(data);
        else send(data);
      },
      terminate: () => {
        dead = true;
      },
    } as unknown as Worker;
  };
  // Every realm's import has finished, so none outlives the stubbed `self`.
  return { start, started: () => started, settled: () => chain };
}

/** One realm's decode module. Bodies read `P10|uid|frames`, the URL picks the uid. */
function realmNamespace(trapFirstDecode: boolean): Record<string, unknown> {
  const memory = new WebAssembly.Memory({ initial: 2 });
  let staged: string | null = null;
  let decodes = 0;
  return {
    default: async () => ({ memory }),
    panic_record_ptr: () => 0,
    panic_record_len: () => 0,
    alloc: () => 1024,
    bulk_ticket: () => 7,
    release_bulk: () => 1,
    stage_part10: (_ticket: number, len: number) => {
      staged = new TextDecoder().decode(new Uint8Array(memory.buffer, 1024, len)).split("|")[1] ?? null;
      return 1;
    },
    staged_identity: () => `2.25.1\\2.25.2\\${staged ?? ""}`,
    stage_kind: () => 0,
    stage_modality: () => "MR",
    release_body: () => {
      staged = null;
      return 1;
    },
    decode_staged: () => {
      decodes += 1;
      if (trapFirstDecode && decodes === 1) throw new WebAssembly.RuntimeError("unreachable");
      if (staged === "poison") throw new WebAssembly.RuntimeError("unreachable");
      if (staged === null) throw "not-staged";
      const view = new DataView(memory.buffer, 4096, 76);
      for (let offset = 0; offset < 76; offset += 4) view.setUint32(offset, 0, true);
      view.setUint32(4, 1, true);
      view.setUint32(8, 1, true);
      view.setUint32(12, 1, true);
      view.setUint32(16, 4, true);
      view.setFloat32(20, 0.5, true);
      view.setFloat32(24, 1, true);
      view.setUint32(36, 1, true);
      view.setUint32(68, 1, true);
      const aspect = new DataView(memory.buffer, 2048, 32);
      aspect.setFloat64(0, 1, true);
      aspect.setFloat64(8, 1, true);
      aspect.setUint32(16, 1, true);
      return 4;
    },
    set_window_rules: () => 1,
    sample_ptr: () => 8192,
    sample_u16_ptr: () => 0,
    sample_bytes_u16: () => 0,
    facts_ptr: () => 4096,
    mask_ptr: () => 0,
    mask_len: () => 0,
    voi_lut_ptr: () => 0,
    voi_lut_len: () => 0,
    display_aspect_staged: () => 32,
    display_aspect_ptr: () => 2048,
  };
}

describe("F-300 AC16 and review DP4, the pool survives a decode worker's trap", () => {
  it("fails the trapping request to its own view, respawns, and still serves the other view's queued fetch", async () => {
    const realms = decodeRealms();
    vi.stubGlobal("fetch", async (url: string) => new Response(`P10|${url.endsWith("a.dcm") ? "2.25.3" : "2.25.4"}|1`));
    const pool = openStackDecodePool({}, { modules: MODULES, decodeWorkers: 1, decodeWorker: () => realms.start() });
    const renderA = renderSink();
    const renderB = renderSink();
    const linkA = connectStackRenderWorker(pool, renderA);
    const linkB = connectStackRenderWorker(pool, renderB);
    const trapped = postStackFetch(pool, 0, linkA, {
      id: 1,
      source: { url: "https://viewer.test/a.dcm", frame: 0 },
      index: 0,
      epoch: 1,
    });
    const queued = postStackFetch(pool, 0, linkB, {
      id: 2,
      source: { url: "https://viewer.test/b.dcm", frame: 0 },
      index: 0,
      epoch: 1,
    });
    // The trapping request fails by name, on its own promise and to its own view.
    expect(await trapped).toEqual({ ok: false, refusal: { code: "trap" } });
    expect(renderA.messages.map((entry) => entry.data)).toContainEqual({
      kind: "failed",
      portId: linkA.portId,
      generation: 1,
      id: 1,
      code: "trap",
    });
    expect(renderB.messages.some((entry) => (entry.data as { kind: string }).kind === "failed")).toBe(false);
    expect((await queued).ok).toBe(true);
    // DP4: the other view's queued request still draws, through a respawned worker.
    await vi.waitFor(() => expect(renderB.frames.map((frame) => frame.data.id)).toEqual([2]), { timeout: 2000 });
    expect(realms.started()).toBe(2);
    expect(renderA.frames).toHaveLength(0);
    // A respawned decode worker draws again for the view whose request trapped.
    expect(
      (await postStackFetch(pool, 0, linkA, {
        id: 3,
        source: { url: "https://viewer.test/a.dcm", frame: 0 },
        index: 0,
        epoch: 1,
      })).ok,
    ).toBe(true);
    await vi.waitFor(() => expect(renderA.frames.map((frame) => frame.data.id)).toEqual([3]), { timeout: 2000 });
    pool.close();
    await realms.settled();
  });
});

describe("F-300 review pass 2 N1 and N2, three traps leave one live port per view", () => {
  it("fails each poison request by name, re-posts none of them, and replaces the slot's port each time", async () => {
    const realms = decodeRealms();
    vi.stubGlobal("fetch", async () => new Response("P10|poison|1"));
    const pool = openStackDecodePool({}, { modules: MODULES, decodeWorkers: 1, decodeWorker: () => realms.start() });
    const renders = [renderSink(), renderSink(), renderSink()];
    const links = renders.map((render) => connectStackRenderWorker(pool, render));
    const source = { url: "https://viewer.test/poison.dcm", frame: 0 };
    // Three views, one request each, so no request supersedes another.
    const outcomes = await Promise.all(
      links.map((link, at) => postStackFetch(pool, 0, link, { id: at + 1, source, index: 0, epoch: 1 })),
    );
    expect(outcomes).toEqual(Array(3).fill({ ok: false, refusal: { code: "trap" } }));
    expect(realms.started()).toBe(4);
    for (const render of renders) {
      const connects = render.messages
        .map((entry) => entry.data as { kind: string; slot?: number })
        .filter((data) => data.kind === "connect");
      expect(connects).toHaveLength(4);
      expect(connects.slice(1).every((data) => data.slot === 0)).toBe(true);
      expect([...render.live.values()].map((held) => held.length)).toEqual([1]);
    }
    pool.close();
    await realms.settled();
  });
});

describe("F-300 review pass 2 S2 and C1, every postStackFetch promise settles", () => {
  /** A decode worker that answers each fetch with `refused`, with or without its key. */
  function refusingWorker(keyed: boolean): Worker {
    const listeners: ((event: { data: unknown }) => void)[] = [];
    return {
      addEventListener: (type: string, listener: (event: { data: unknown }) => void) => {
        if (type === "message") listeners.push(listener);
      },
      postMessage: (data: { kind: string; id: number; portId: number; generation: number }) => {
        if (data.kind !== "fetch") return;
        const reply = keyed
          ? { kind: "refused", id: data.id, portId: data.portId, generation: data.generation, code: "InvalidValue" }
          : { kind: "refused", id: data.id, code: "InvalidValue" };
        setTimeout(() => listeners.forEach((listener) => listener({ data: reply })), 0);
      },
      terminate: () => undefined,
    } as unknown as Worker;
  }

  it("C1: settles with the worker's refusal of that fetch, named by port and generation", async () => {
    const pool = openStackDecodePool({}, { modules: MODULES, decodeWorkers: 1, decodeWorker: () => refusingWorker(true) });
    const link = connectStackRenderWorker(pool, recordedWorker());
    const outcome = postStackFetch(pool, 0, link, {
      id: 5,
      source: { url: "https://viewer.test/a.dcm", frame: 0 },
      index: 0,
      epoch: 1,
    });
    expect(await outcome).toEqual({ ok: false, refusal: { code: "refused", reason: "InvalidValue" } });
    pool.close();
  });

  it("is not settled by a refusal that carries only a matching id", async () => {
    const pool = openStackDecodePool({}, { modules: MODULES, decodeWorkers: 1, decodeWorker: () => refusingWorker(false) });
    const link = connectStackRenderWorker(pool, recordedWorker());
    let settled: unknown = null;
    const outcome = postStackFetch(pool, 0, link, {
      id: 5,
      source: { url: "https://viewer.test/a.dcm", frame: 0 },
      index: 0,
      epoch: 1,
    }).then((value) => (settled = value));
    await new Promise((resolve) => setTimeout(resolve, 20));
    expect(settled).toBeNull();
    pool.close();
    await outcome;
    expect(settled).toEqual({ ok: false, refusal: { code: "aborted" } });
  });

  it("Q1: a release refused under the same id leaves the fetch to its own answer", async () => {
    const posted: unknown[] = [];
    const real = await realDecodeWorker(posted);
    let deliver: (response: Response) => void = () => undefined;
    vi.stubGlobal("fetch", () => new Promise<Response>((resolve) => (deliver = resolve)));
    const pool = openStackDecodePool({}, { modules: MODULES, decodeWorkers: 1, decodeWorker: () => real });
    const link = connectStackRenderWorker(pool, recordedWorker());
    const outcome = postStackFetch(pool, 0, link, {
      id: 5,
      source: { url: "https://viewer.test/a.dcm", frame: 0 },
      index: 0,
      epoch: 1,
    });
    await vi.waitFor(() => expect(posted).toHaveLength(0));
    // F-302's releaseBodies() will send release with its own id, here the same one.
    real.postMessage({ kind: "release", id: 5, stray: true });
    await vi.waitFor(() => expect(posted).toContainEqual(expect.objectContaining({ kind: "release-refused", id: 5, code: "UnknownOption" })));
    deliver(new Response("P10"));
    expect(await outcome).toMatchObject({ ok: true });
    pool.close();
  });

  it("settles a pending fetch with aborted when the pool closes", async () => {
    const pool = openStackDecodePool({}, { modules: MODULES, decodeWorkers: 1, decodeWorker: () => recordedWorker() });
    const link = connectStackRenderWorker(pool, recordedWorker());
    const outcome = postStackFetch(pool, 0, link, {
      id: 6,
      source: { url: "https://viewer.test/a.dcm", frame: 0 },
      index: 0,
      epoch: 1,
    });
    pool.close();
    expect(await outcome).toEqual({ ok: false, refusal: { code: "aborted" } });
  });
});

describe("F-302 AC6, releaseBodies() is the page-level purge of staged bodies", () => {
  /** A decode worker with nothing staged: every release answers released false. */
  function emptyWorker(): Worker & Recorded {
    const listeners: ((event: { data: unknown }) => void)[] = [];
    const worker = recordedWorker();
    const post = (worker as unknown as { postMessage: (data: unknown) => void }).postMessage;
    return Object.assign(worker, {
      addEventListener: (type: string, listener: (event: { data: unknown }) => void) => {
        if (type === "message") listeners.push(listener);
      },
      postMessage: (data: { kind: string; id: number }) => {
        post(data);
        if (data.kind !== "release") return;
        setTimeout(() => listeners.forEach((listener) => listener({ data: { kind: "released", id: data.id, released: false } })), 0);
      },
    });
  }

  it("drops a body staged for two views' ports once, calling release_body, and a second call drops none", async () => {
    const posted: unknown[] = [];
    let releases = 0;
    const real = await realDecodeWorker(posted, () => {
      const namespace = decodeNamespace();
      const release = namespace.release_body as () => number;
      return {
        ...namespace,
        release_body: () => {
          releases += 1;
          return release();
        },
      };
    });
    const empty = emptyWorker();
    vi.stubGlobal("fetch", async () => new Response("P10"));
    const pool = openStackDecodePool({}, {
      modules: MODULES,
      decodeWorkers: 2,
      decodeWorker: (index) => (index === 0 ? real : empty),
    });
    const linkA = connectStackRenderWorker(pool, recordedWorker());
    const linkB = connectStackRenderWorker(pool, recordedWorker());
    const source = { url: "https://viewer.test/files/a.dcm", frame: 0 };
    expect((await postStackFetch(pool, 0, linkA, { id: 1, source, index: 0, epoch: 1 })).ok).toBe(true);
    expect((await postStackFetch(pool, 0, linkB, { id: 2, source, index: 0, epoch: 1 })).ok).toBe(true);
    // One body, served to both ports. Nothing has released it yet.
    expect(releases).toBe(0);
    expect(await pool.releaseBodies()).toBe(1);
    expect(releases).toBe(1);
    // Untagged: no port names it, so the body went whatever ports it served.
    const sent = empty.messages.map((entry) => entry.data as Record<string, unknown>).filter((data) => data.kind === "release");
    expect(sent).toHaveLength(1);
    expect(Object.keys(sent[0] as object).sort()).toEqual(["id", "kind"]);
    expect(await pool.releaseBodies()).toBe(0);
    expect(releases).toBe(1);
    pool.close();
  });

  it("counts no slot a lazy stock pool never started", async () => {
    vi.stubGlobal("navigator", { hardwareConcurrency: 4 });
    const workers: (Worker & Recorded)[] = [];
    vi.stubGlobal("Worker", function () {
      const worker = emptyWorker();
      workers.push(worker);
      return worker;
    });
    const pool = openStackDecodePool({}, { modules: MODULES });
    expect(pool.size).toBe(4);
    // The stock default starts slot 0 at open and the rest on first demand.
    expect(workers).toHaveLength(1);
    expect(await pool.releaseBodies()).toBe(0);
    expect(workers).toHaveLength(1);
    pool.close();
  });

  it("a closed pool resolves 0 and posts nothing", async () => {
    const worker = emptyWorker();
    const pool = openStackDecodePool({}, { modules: MODULES, decodeWorkers: 1, decodeWorker: () => worker });
    pool.close();
    const before = worker.messages.length;
    expect(await pool.releaseBodies()).toBe(0);
    expect(worker.messages.length).toBe(before);
  });

  it("closing the pool with a release in flight resolves it with nothing counted", async () => {
    const pool = openStackDecodePool({}, { modules: MODULES, decodeWorkers: 2, decodeWorker: () => recordedWorker() });
    const pending = pool.releaseBodies();
    pool.close();
    expect(await pending).toBe(0);
  });

  it("a release-refused answer counts nothing, and a decode worker's trap settles its release", async () => {
    const listeners: ((event: { data: unknown }) => void)[][] = [[], []];
    const workers: (Worker & Recorded)[] = [];
    const pool = openStackDecodePool({}, {
      modules: MODULES,
      decodeWorkers: 2,
      decodeWorker: (index) => {
        const worker = recordedWorker();
        Object.assign(worker, {
          addEventListener: (type: string, listener: (event: { data: unknown }) => void) => {
            if (type === "message") listeners[index]?.push(listener);
          },
        });
        workers.push(worker);
        return worker;
      },
    });
    const pending = pool.releaseBodies();
    const ids = workers.map((worker) => (worker.messages.at(-1)?.data as { id: number }).id);
    for (const listener of listeners[0] ?? []) listener({ data: { kind: "release-refused", id: ids[0], code: "UnknownOption" } });
    // A snapshot: the respawned worker's listener joins the same list.
    for (const listener of [...(listeners[1] ?? [])]) listener({ data: { kind: "trap", code: 1 } });
    expect(await pending).toBe(0);
    pool.close();
  });
});

describe("F-302 S4, releaseBodies() aborts every view's fetch in flight", () => {
  it("view A's fetch in flight resolves aborted, and nothing of the old study is staged afterwards", async () => {
    const posted: unknown[] = [];
    let stages = 0;
    const real = await realDecodeWorker(posted, () => {
      const namespace = decodeNamespace();
      const stage = namespace.stage_part10 as (...args: unknown[]) => number;
      return {
        ...namespace,
        stage_part10: (...args: unknown[]) => {
          stages += 1;
          return stage(...args);
        },
      };
    });
    let deliver: (response: Response) => void = () => undefined;
    // The fetch honours its signal, as the browser's does.
    vi.stubGlobal(
      "fetch",
      (_url: string, init: { signal?: AbortSignal }) =>
        new Promise<Response>((resolve, reject) => {
          deliver = resolve;
          init.signal?.addEventListener("abort", () => reject(new DOMException("aborted", "AbortError")));
        }),
    );
    const pool = openStackDecodePool({}, { modules: MODULES, decodeWorkers: 1, decodeWorker: () => real });
    const linkA = connectStackRenderWorker(pool, recordedWorker());
    connectStackRenderWorker(pool, recordedWorker());
    const outcome = postStackFetch(pool, 0, linkA, {
      id: 1,
      source: { url: "https://viewer.test/old/a.dcm", frame: 0 },
      index: 0,
      epoch: 1,
    });
    // No view names the purge: it is untagged, page level.
    const bodies = pool.releaseBodies();
    await new Promise((resolve) => setTimeout(resolve, 20));
    // A late response of the old study arrives after the purge.
    deliver(new Response("P10"));
    expect(await outcome).toEqual({ ok: false, refusal: { code: "aborted" } });
    expect(await bodies).toBe(0);
    await new Promise((resolve) => setTimeout(resolve, 20));
    expect(stages).toBe(0);
    pool.close();
  });
});
