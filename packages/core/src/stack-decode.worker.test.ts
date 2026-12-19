/**
 * The packaged stack decode worker, F-300 AC16, AC22 and AC23, and F-299's
 * fetch handler, F-299 AC8 to AC12.
 *
 * The worker module is imported for its side effects into a stubbed realm,
 * the `video.worker.test.ts` pattern: it binds `self.onmessage`, and its
 * `start` message names a mocked glue namespace this file owns. The mocked
 * module stands in for the decode module's exports only as far as their
 * documented contracts go (`remote.rs`): a body that is not the fake's Part
 * 10 shape refuses `not-part10`, a frame past the count refuses `frame`,
 * `release_body` answers 1. Each frame's samples are `frame * 100 + i` as
 * f32, so a worker that asked for the wrong frame is visible in the bytes.
 * `fetch` is stubbed per test, and the ports are real `MessageChannel`s.
 */

import { afterEach, describe, expect, it, vi } from "vitest";

import { readFrameFacts } from "./frame-facts.js";

const MODULE_URL = "/test/stub/stack-decode/ocelli_wasm.js";
const SLOT = 1024;
const ASPECT = 2048;
const FACTS = 4096;
const VOI = 8192;
const SAMPLE = 16384;
/** The u16 wire's own buffer, apart from the f32 samples as in the module. */
const SAMPLE_U16 = 32768;
const COLUMNS = 4;
const ROWS = 3;
const SAMPLE_BYTES = COLUMNS * ROWS * 4;
const URL_A = "https://viewer.test/files/a/b/c.dcm?view=orig&_cb=7";
const URL_B = "https://viewer.test/files/a/b/d.dcm?view=orig&_cb=7";
const FETCH_CAP = 64 * 1024 * 1024;

interface FakeOptions {
  modality?: (uid: string) => string;
  /** Every decode writes a VOI LUT item and code 5. */
  voiLut?: boolean;
  /**
   * F-325. Every decode also writes an all-exact u16 wire of half the f32
   * length and reports it, so the frame travels as words.
   */
  u16?: boolean;
  /**
   * F-325. A reported u16 length that is not half the f32 length, so the
   * decode worker's cross-check refuses it and the frame travels as f32.
   */
  u16Len?: number;
  /** `decode_staged` traps on this call number, 1-based. */
  trapOnDecode?: number;
  /**
   * `decode_staged` throws these `RemoteError` codes, one per call, in
   * order, after the staged instance is found. `remote.rs` documents each
   * as preserving the staged instance.
   */
  decodeRefusals?: string[];
}

interface FakeDecode {
  readonly namespace: Record<string, unknown>;
  readonly calls: string[];
}

/** The F-202 plan's facts table, typed in as literals. */
function writeFacts(memory: WebAssembly.Memory, frame: number, frames: number, voi: boolean): void {
  const view = new DataView(memory.buffer, FACTS, 76);
  for (let offset = 0; offset < 76; offset += 4) view.setUint32(offset, 0, true);
  view.setUint32(0, 0, true);
  view.setUint32(4, COLUMNS, true);
  view.setUint32(8, ROWS, true);
  view.setUint32(12, frames, true);
  view.setUint32(16, SAMPLE_BYTES, true);
  view.setFloat32(20, voi ? 0 : 40, true);
  view.setFloat32(24, voi ? 0 : 400, true);
  view.setUint32(28, 0, true);
  view.setUint32(36, voi ? 5 : 0, true);
  view.setUint32(40, voi ? 0xffff_ffff : 0, true);
  view.setBigUint64(52, 0x1000n + BigInt(frame), true);
  view.setBigUint64(60, 1n, true);
  view.setUint32(68, 1, true);
}

function fakeDecode(options: FakeOptions = {}): FakeDecode {
  const memory = new WebAssembly.Memory({ initial: 2 });
  const calls: string[] = [];
  let allocated = 0;
  let staged: { uid: string; frames: number } | null = null;
  let decodes = 0;
  let voiLen = 0;
  const namespace = {
    default: async () => ({ memory }),
    install_panic_hook: () => undefined,
    panic_record_ptr: () => 0,
    panic_record_len: () => 0,
    alloc: (len: number) => {
      calls.push("alloc");
      allocated = len;
      return SLOT;
    },
    bulk_ticket: () => 7,
    release_bulk: (ticket: number) => (ticket === 7 ? 1 : 0),
    stage_part10: (ticket: number, len: number, study: string, series: string, instance: string) => {
      calls.push("stage_part10");
      if (ticket !== 7 || len !== allocated) throw "staged";
      if (study !== "" || series !== "" || instance !== "") throw "wrong-uid";
      const text = new TextDecoder().decode(new Uint8Array(memory.buffer, SLOT, len));
      const parts = text.split("|");
      if (parts.length !== 3 || parts[0] !== "P10") throw "not-part10";
      staged = { uid: parts[1] ?? "", frames: Number(parts[2]) };
      return staged.frames;
    },
    stage_body: (ticket: number, len: number) => {
      calls.push("stage_body");
      if (ticket !== 7 || len !== allocated) throw "staged";
      const parts = new TextDecoder().decode(new Uint8Array(memory.buffer, SLOT, len)).split("|");
      if (parts.length !== 3 || parts[0] !== "P10") throw "not-part10";
      staged = { uid: parts[1] ?? "", frames: Number(parts[2]) };
      return staged.frames;
    },
    staged_identity: () => {
      if (staged === null) throw "not-staged";
      return `2.25.1\\2.25.2\\${staged.uid}`;
    },
    stage_kind: () => 0,
    stage_modality: () => options.modality?.(staged?.uid ?? "") ?? "CT",
    release_body: () => {
      calls.push("release_body");
      staged = null;
      return 1;
    },
    decode_staged: (frame: number, study: string, series: string, instance: string) => {
      decodes += 1;
      calls.push(`decode_staged:${frame}`);
      if (options.trapOnDecode === decodes) throw new WebAssembly.RuntimeError("unreachable");
      if (staged === null || study !== "2.25.1" || series !== "2.25.2" || instance !== staged.uid) {
        throw "wrong-uid";
      }
      if (frame >= staged.frames) throw "frame";
      const refusal = options.decodeRefusals?.shift();
      if (refusal !== undefined) throw refusal;
      const samples = new Float32Array(memory.buffer, SAMPLE, COLUMNS * ROWS);
      for (let i = 0; i < samples.length; i += 1) samples[i] = frame * 100 + i;
      if (options.u16 === true) {
        // F-325. The same samples as words, the compact form.
        const words = new Uint16Array(memory.buffer, SAMPLE_U16, COLUMNS * ROWS);
        for (let i = 0; i < words.length; i += 1) words[i] = (frame * 100 + i) % 65_536;
      }
      writeFacts(memory, frame, staged.frames, options.voiLut === true);
      voiLen = 0;
      if (options.voiLut === true) {
        // An 8-bit item, first mapped -2, data [0, 85, 170, 255], AC6's wire.
        const voi = new DataView(memory.buffer, VOI, 32);
        voi.setUint32(0, 4, true);
        voi.setInt32(4, -2, true);
        voi.setUint32(8, 8, true);
        voi.setUint32(12, 4, true);
        [0, 85, 170, 255].forEach((value, i) => voi.setFloat32(16 + i * 4, value, true));
        voiLen = 32;
      }
      // Pixel Spacing 2\1, PS3.3 10.7.1.3: rows 2 mm apart, columns 1 mm.
      const aspect = new DataView(memory.buffer, ASPECT, 32);
      aspect.setFloat64(0, 2, true);
      aspect.setFloat64(8, 1, true);
      aspect.setUint32(16, 1, true);
      aspect.setUint32(20, 0, true);
      aspect.setUint32(24, 0, true);
      aspect.setUint32(28, 0, true);
      return SAMPLE_BYTES;
    },
    set_window_rules: (rule: number, pt: number, upper: number, target: number, min: number) => {
      calls.push(pt === 0 ? `set_window_rules:${rule}:${pt}` : `set_window_rules:${rule}:${pt}:${upper}:${target}:${min}`);
      return rule <= 1 && pt <= 1 ? 1 : 0;
    },
    sample_ptr: () => SAMPLE,
    sample_u16_ptr: () => (options.u16 === true ? SAMPLE_U16 : 0),
    sample_bytes_u16: () => (options.u16 === true ? (options.u16Len ?? SAMPLE_BYTES / 2) : 0),
    facts_ptr: () => FACTS,
    mask_ptr: () => 0,
    mask_len: () => 0,
    voi_lut_ptr: () => VOI,
    voi_lut_len: () => voiLen,
    display_aspect_staged: () => 32,
    display_aspect_ptr: () => ASPECT,
  };
  return { namespace, calls };
}

interface Reply {
  kind: string;
  id?: number;
  ok?: boolean;
  refusal?: { code: string; status?: number };
  released?: boolean;
  code?: string | number;
  facts?: ArrayBuffer;
  modality?: string;
}

interface PortFrame {
  kind: string;
  id: number;
  index: number;
  epoch: number;
  buffer: ArrayBuffer;
  meta: { frame: number; bytes: number };
  sampleFormat?: string;
  facts: ArrayBuffer;
  aspect: { rowStep: number; columnStep: number };
  voiLut?: ArrayBuffer;
}

let replies: Reply[] = [];
const channels: MessageChannel[] = [];

afterEach(() => {
  for (const channel of channels.splice(0)) {
    channel.port1.close();
    channel.port2.close();
  }
  vi.unstubAllGlobals();
  vi.doUnmock(MODULE_URL);
});

async function boot(
  fake: FakeDecode,
  defaultWindow = "auto",
  extra: Record<string, unknown> = {},
): Promise<(data: unknown) => void> {
  vi.resetModules();
  replies = [];
  vi.doMock(MODULE_URL, () => fake.namespace);
  vi.stubGlobal("self", {
    onmessage: null,
    postMessage: (message: Reply) => replies.push(message),
  });
  await import("./stack-decode.worker.js");
  const realm = self as unknown as { onmessage: ((event: { data: unknown }) => void) | null };
  expect(realm.onmessage).toBeTypeOf("function");
  const send = (data: unknown): void => realm.onmessage?.({ data });
  send({
    kind: "start",
    module: MODULE_URL,
    defaultWindow,
    fetch: { credentials: "same-origin", headers: {}, cache: "default" },
    ...extra,
  });
  return send;
}

/** Connect one view's port and collect the frames posted on it. */
function connect(send: (data: unknown) => void, portId: number): PortFrame[] {
  const channel = new MessageChannel();
  channels.push(channel);
  const frames: PortFrame[] = [];
  channel.port2.onmessage = (event: MessageEvent<PortFrame>) => frames.push(event.data);
  send({ kind: "connect", portId, port: channel.port1 });
  return frames;
}

function part10(uid: string, frames: number): ArrayBuffer {
  return new TextEncoder().encode(`P10|${uid}|${frames}`).slice().buffer;
}

/** A stream that counts pulls and cancels, read only on demand. */
function countedStream(chunks: () => Uint8Array | null): {
  stream: ReadableStream<Uint8Array>;
  pulls: () => number;
  cancelled: () => boolean;
} {
  let pulls = 0;
  let cancelled = false;
  const stream = new ReadableStream<Uint8Array>(
    {
      pull(controller) {
        pulls += 1;
        const next = chunks();
        if (next === null) controller.close();
        else controller.enqueue(next);
      },
      cancel() {
        cancelled = true;
      },
    },
    { highWaterMark: 0 },
  );
  return { stream, pulls: () => pulls, cancelled: () => cancelled };
}

function fetchStub(respond: (url: string, init: RequestInit) => Promise<Response>): { count: () => number; inits: RequestInit[] } {
  let count = 0;
  const inits: RequestInit[] = [];
  vi.stubGlobal("fetch", (url: string, init: RequestInit) => {
    count += 1;
    inits.push(init);
    return respond(url, init);
  });
  return { count: () => count, inits };
}

function fetchMessage(id: number, portId: number, url: string, frame: number): unknown {
  return { kind: "fetch", id, portId, generation: id, url, frame, index: frame, epoch: 1 };
}

async function reply(id: number, kind = "fetched"): Promise<Reply> {
  await vi.waitFor(() => expect(replies.some((r) => r.kind === kind && r.id === id)).toBe(true));
  const found = replies.find((r) => r.kind === kind && r.id === id);
  if (found === undefined) throw new Error("unreachable");
  return found;
}

function firstSample(frame: PortFrame): number {
  return new Float32Array(frame.buffer)[0] ?? Number.NaN;
}

describe("F-299 AC8, a frame of a Part 10 file by URL", () => {
  it("decodes the 0-based frame, reuses the staged file and keeps it on a frame refusal", async () => {
    const fake = fakeDecode();
    const send = await boot(fake);
    const frames = connect(send, 1);
    const fetched = fetchStub(async () => new Response(part10("2.25.3", 3)));

    send(fetchMessage(1, 1, URL_A, 2));
    expect((await reply(1)).ok).toBe(true);
    await vi.waitFor(() => expect(frames).toHaveLength(1));
    // Frame 2 is the third frame: samples 200, 201, ...
    expect(frames[0]?.meta.frame).toBe(2);
    expect(firstSample(frames[0] as PortFrame)).toBe(200);

    send(fetchMessage(2, 1, URL_A, 0));
    expect((await reply(2)).ok).toBe(true);
    await vi.waitFor(() => expect(frames).toHaveLength(2));
    expect(firstSample(frames[1] as PortFrame)).toBe(0);
    expect(fetched.count()).toBe(1);

    send(fetchMessage(3, 1, URL_A, 3));
    expect((await reply(3)).refusal).toEqual({ code: "frame" });
    send(fetchMessage(4, 1, URL_A, 1));
    expect((await reply(4)).ok).toBe(true);
    expect(fetched.count()).toBe(1);
    expect(fake.calls.filter((name) => name === "release_body")).toHaveLength(0);
  });

  it("reads a second, shorter body through the same scratch without the first body's length", async () => {
    const fake = fakeDecode();
    const send = await boot(fake);
    const frames = connect(send, 1);
    // The first body is longer than the second, so a scratch returned whole
    // rather than sliced to the read length would carry the first body's tail.
    const fetched = fetchStub(async (url) =>
      url === URL_A ? new Response(part10("2.25.30", 12)) : new Response(part10("2.25.4", 1)),
    );

    send(fetchMessage(1, 1, URL_A, 0));
    expect((await reply(1)).ok).toBe(true);
    await vi.waitFor(() => expect(frames).toHaveLength(1));
    send(fetchMessage(2, 1, URL_B, 0));
    expect((await reply(2)).ok).toBe(true);
    await vi.waitFor(() => expect(frames).toHaveLength(2));
    expect(fetched.count()).toBe(2);
    expect(frames[1]?.meta.frame).toBe(0);
    expect(readFrameFacts(frames[1]?.facts as ArrayBuffer)?.frames).toBe(1);
    expect(firstSample(frames[1] as PortFrame)).toBe(0);
  });

  it("sends the start message's fetch options and stages with the file's own identity", async () => {
    const fake = fakeDecode();
    const send = await boot(fake);
    connect(send, 1);
    const fetched = fetchStub(async () => new Response(part10("2.25.3", 1)));
    send(fetchMessage(1, 1, URL_A, 0));
    const answer = await reply(1);
    expect(answer.ok).toBe(true);
    expect(answer.modality).toBe("CT");
    expect(readFrameFacts(answer.facts as ArrayBuffer)?.columns).toBe(COLUMNS);
    expect(fetched.inits[0]?.credentials).toBe("same-origin");
    expect(fetched.inits[0]?.cache).toBe("default");
    expect(fetched.inits[0]?.signal).toBeInstanceOf(AbortSignal);
  });
});

it("F-328 marks the staged PET instance on demand and prefetch without marking the next CT instance", async () => {
  const fake = fakeDecode({ modality: (uid) => uid === "2.25.3" ? "PT " : "CT" });
  const send = await boot(fake);
  const frames = connect(send, 1);
  fetchStub(async (url) => new Response(part10(url === URL_A ? "2.25.3" : "2.25.4", 3)));
  send(fetchMessage(1, 1, URL_A, 0));
  expect((await reply(1)).ok).toBe(true);
  send({ kind: "fetch", id: 2, portId: 1, generation: 2, url: URL_A, frame: 1, index: 1, epoch: 1, prefetch: true });
  expect((await reply(2)).ok).toBe(true);
  send(fetchMessage(3, 1, URL_B, 0));
  expect((await reply(3)).ok).toBe(true);
  await vi.waitFor(() => expect(frames).toHaveLength(3));
  expect(frames[0]).toMatchObject({ pet: true });
  expect(frames[1]).toMatchObject({ pet: true, prefetch: true });
  expect(frames[2]).not.toHaveProperty("pet");
});

// `decode_staged`'s documented refusals (`remote.rs`, `RemoteError`):
// `voi-lut` and `modality-lut` for a colour frame carrying a VOI LUT or a
// Modality LUT Sequence, PS3.3 C.11.2 and C.11.1, and `reconstruction-busy`,
// "All JPEG XL reconstruction workspaces are in use. Retry this frame." Each
// preserves the staged instance, so each reaches the caller by its own name,
// not as `decode`, and a retry of the same URL needs no network request.
describe("F-299, decode_staged's named refusals reach the caller", () => {
  for (const code of ["voi-lut", "modality-lut", "reconstruction-busy"] as const) {
    it(`replies ${code} by name, posts nothing, and keeps the file staged`, async () => {
      const fake = fakeDecode({ decodeRefusals: [code] });
      const send = await boot(fake);
      const frames = connect(send, 1);
      const fetched = fetchStub(async () => new Response(part10("2.25.3", 1)));
      send(fetchMessage(1, 1, URL_A, 0));
      const answer = await reply(1);
      expect(answer.ok).toBe(false);
      expect(answer.refusal).toEqual({ code });
      expect(frames).toHaveLength(0);
      send(fetchMessage(2, 1, URL_A, 0));
      expect((await reply(2)).ok).toBe(true);
      await vi.waitFor(() => expect(frames).toHaveLength(1));
      expect(fetched.count()).toBe(1);
      expect(fake.calls.filter((name) => name === "release_body")).toHaveLength(0);
    });
  }
});

describe("F-299 AC9 and AC10, status and the 64 MiB cap", () => {
  for (const status of [404, 401]) {
    it(`refuses ${status} as http with the body never read`, async () => {
      const send = await boot(fakeDecode());
      connect(send, 1);
      const body = countedStream(() => new Uint8Array(8));
      fetchStub(async () => new Response(body.stream, { status }));
      send(fetchMessage(1, 1, URL_A, 0));
      expect((await reply(1)).refusal).toEqual({ code: "http", status });
      expect(body.pulls()).toBe(0);
      expect(body.cancelled()).toBe(true);
    });
  }

  it("refuses a declared Content-Length of 67108865 before reading", async () => {
    const fake = fakeDecode();
    const send = await boot(fake);
    connect(send, 1);
    const body = countedStream(() => new Uint8Array(8));
    fetchStub(async () => new Response(body.stream, { headers: { "content-length": String(FETCH_CAP + 1) } }));
    send(fetchMessage(1, 1, URL_A, 0));
    expect((await reply(1)).refusal).toEqual({ code: "too-large" });
    expect(body.pulls()).toBe(0);
    expect(fake.calls).not.toContain("alloc");
  });

  it("cancels an undeclared stream at the cap", async () => {
    const fake = fakeDecode();
    const send = await boot(fake);
    connect(send, 1);
    const chunk = new Uint8Array(1024 * 1024);
    const body = countedStream(() => chunk);
    fetchStub(async () => new Response(body.stream));
    send(fetchMessage(1, 1, URL_A, 0));
    expect((await reply(1)).refusal).toEqual({ code: "too-large" });
    // 64 chunks are exactly the cap. The 65th passes it and the read stops.
    expect(body.pulls()).toBe(65);
    expect(body.cancelled()).toBe(true);
    expect(fake.calls).not.toContain("alloc");
  });
});

/** A fetch that settles only when the test says, or rejects on abort. */
function heldFetch(): {
  release: (url: string, response: Response) => void;
  count: () => number;
} {
  const pending = new Map<string, (response: Response) => void>();
  let count = 0;
  vi.stubGlobal("fetch", (url: string, init: RequestInit) => {
    count += 1;
    return new Promise<Response>((resolve, reject) => {
      pending.set(`${url}#${count}`, resolve);
      init.signal?.addEventListener("abort", () => reject(new DOMException("aborted", "AbortError")));
    });
  });
  return {
    release(url, response) {
      for (const [key, resolve] of pending) {
        if (key.startsWith(`${url}#`)) {
          pending.delete(key);
          resolve(response);
          return;
        }
      }
      throw new Error(`no fetch pending for ${url}`);
    },
    count: () => count,
  };
}

describe("F-299 AC11 and F-300 AC23, one view never aborts another", () => {
  it("aborts an older fetch from the same port, and only the newer stages", async () => {
    const fake = fakeDecode();
    const send = await boot(fake);
    const frames = connect(send, 1);
    const held = heldFetch();
    send(fetchMessage(1, 1, URL_A, 0));
    await vi.waitFor(() => expect(held.count()).toBe(1));
    send(fetchMessage(2, 1, URL_B, 0));
    expect((await reply(1)).refusal).toEqual({ code: "aborted" });
    await vi.waitFor(() => expect(held.count()).toBe(2));
    held.release(URL_B, new Response(part10("2.25.4", 1)));
    expect((await reply(2)).ok).toBe(true);
    expect(fake.calls.filter((name) => name === "stage_part10")).toHaveLength(1);
    await vi.waitFor(() => expect(frames).toHaveLength(1));
    expect(frames[0]?.id).toBe(2);
  });

  it("makes another port's fetch wait, aborts nothing, and posts each frame on its own port", async () => {
    const send = await boot(fakeDecode());
    const portA = connect(send, 1);
    const portB = connect(send, 2);
    const held = heldFetch();
    send(fetchMessage(1, 1, URL_A, 0));
    await vi.waitFor(() => expect(held.count()).toBe(1));
    send(fetchMessage(2, 2, URL_B, 0));
    // B waits behind A: no second network request yet, and A is not aborted.
    await new Promise((resolve) => setTimeout(resolve, 20));
    expect(held.count()).toBe(1);
    expect(replies.filter((r) => r.kind === "fetched")).toHaveLength(0);
    held.release(URL_A, new Response(part10("2.25.3", 1)));
    expect((await reply(1)).ok).toBe(true);
    await vi.waitFor(() => expect(held.count()).toBe(2));
    held.release(URL_B, new Response(part10("2.25.4", 1)));
    expect((await reply(2)).ok).toBe(true);
    await vi.waitFor(() => expect(portA).toHaveLength(1));
    await vi.waitFor(() => expect(portB).toHaveLength(1));
    expect(portA[0]?.id).toBe(1);
    expect(portB[0]?.id).toBe(2);
  });

  it("scopes a tagged release to its port, and an untagged release purges", async () => {
    const fake = fakeDecode();
    const send = await boot(fake);
    connect(send, 1);
    const portB = connect(send, 2);
    const fetched = fetchStub(async () => new Response(part10("2.25.3", 2)));
    send(fetchMessage(1, 1, URL_A, 0));
    expect((await reply(1)).ok).toBe(true);
    send(fetchMessage(2, 2, URL_A, 0));
    expect((await reply(2)).ok).toBe(true);
    expect(fetched.count()).toBe(1);

    send({ kind: "release", id: 3, portId: 1 });
    expect((await reply(3, "released")).released).toBe(false);
    expect(fake.calls).not.toContain("release_body");
    send(fetchMessage(4, 2, URL_A, 1));
    expect((await reply(4)).ok).toBe(true);
    expect(fetched.count()).toBe(1);
    await vi.waitFor(() => expect(portB).toHaveLength(2));

    send({ kind: "release", id: 5, portId: 2 });
    expect((await reply(5, "released")).released).toBe(true);
    expect(fake.calls.filter((name) => name === "release_body")).toHaveLength(1);

    send(fetchMessage(6, 1, URL_A, 0));
    expect((await reply(6)).ok).toBe(true);
    send(fetchMessage(7, 2, URL_A, 0));
    expect((await reply(7)).ok).toBe(true);
    expect(fetched.count()).toBe(2);
    send({ kind: "release", id: 8 });
    expect((await reply(8, "released")).released).toBe(true);
    expect(fake.calls.filter((name) => name === "release_body")).toHaveLength(2);
  });
});

describe("F-299 AC12, a refused fetch keeps the staged file", () => {
  it("keeps A through 404, a network error and a too-large body, and drops it for a body that is not Part 10", async () => {
    const fake = fakeDecode();
    const send = await boot(fake);
    connect(send, 1);
    const responses: (() => Promise<Response>)[] = [
      async () => new Response(part10("2.25.3", 2)),
      async () => new Response("missing", { status: 404 }),
      async () => {
        throw new TypeError("network");
      },
      async () => new Response("x", { headers: { "content-length": String(FETCH_CAP + 1) } }),
      async () => new Response("<html>not a file</html>"),
      async () => new Response(part10("2.25.3", 2)),
    ];
    const fetched = fetchStub(() => {
      const next = responses.shift();
      if (next === undefined) throw new Error("no response left");
      return next();
    });
    send(fetchMessage(1, 1, URL_A, 0));
    expect((await reply(1)).ok).toBe(true);
    const refusals = [
      { code: "http", status: 404 },
      { code: "network" },
      { code: "too-large" },
    ];
    let id = 10;
    for (const refusal of refusals) {
      send(fetchMessage(id, 1, URL_B, 0));
      expect((await reply(id)).refusal).toEqual(refusal);
      send(fetchMessage(id + 1, 1, URL_A, 1));
      expect((await reply(id + 1)).ok).toBe(true);
      id += 2;
    }
    expect(fetched.count()).toBe(4);
    expect(fake.calls).not.toContain("release_body");

    send(fetchMessage(20, 1, URL_B, 0));
    expect((await reply(20)).refusal).toEqual({ code: "not-part10" });
    send(fetchMessage(21, 1, URL_A, 0));
    expect((await reply(21)).ok).toBe(true);
    expect(fetched.count()).toBe(6);
  });
});

describe("F-300 AC22 decode half, and the VOI LUT wire", () => {
  it("forwards the display aspect record on the frame message", async () => {
    const send = await boot(fakeDecode());
    const frames = connect(send, 1);
    fetchStub(async () => new Response(part10("2.25.3", 1)));
    send(fetchMessage(1, 1, URL_A, 0));
    await vi.waitFor(() => expect(frames).toHaveLength(1));
    expect(frames[0]?.aspect).toMatchObject({ rowStep: 2, columnStep: 1 });
  });

  it("carries the item's wire as its own field beside a code 5 record", async () => {
    const send = await boot(fakeDecode({ voiLut: true }));
    const frames = connect(send, 1);
    fetchStub(async () => new Response(part10("2.25.3", 1)));
    send(fetchMessage(1, 1, URL_A, 0));
    await vi.waitFor(() => expect(frames).toHaveLength(1));
    const frame = frames[0] as PortFrame;
    expect(readFrameFacts(frame.facts)?.windowSource).toBe("voi-lut");
    expect(frame.voiLut?.byteLength).toBe(32);
    const wire = new DataView(frame.voiLut as ArrayBuffer);
    expect(wire.getInt32(4, true)).toBe(-2);
    expect(wire.getFloat32(16 + 12, true)).toBe(255);
  });

  it("stores the start message's window rule once at instance start", async () => {
    const fake = fakeDecode();
    const send = await boot(fake, "range");
    connect(send, 1);
    fetchStub(async () => new Response(part10("2.25.3", 1)));
    send(fetchMessage(1, 1, URL_A, 0));
    await reply(1);
    expect(fake.calls.filter((name) => name.startsWith("set_window_rules"))).toEqual(["set_window_rules:1:0"]);
  });

  for (const [name, ptWindow] of [
    ["sampleTarget 0", { upper: 0.995, sampleTarget: 0, minCount: 10 }],
    ["sampleTarget 2.5", { upper: 0.995, sampleTarget: 2.5, minCount: 10 }],
    ["sampleTarget 2^32 + 5", { upper: 0.995, sampleTarget: 2 ** 32 + 5, minCount: 10 }],
    ["minCount -1", { upper: 0.995, sampleTarget: 200_000, minCount: -1 }],
    ["upper 0", { upper: 0, sampleTarget: 200_000, minCount: 10 }],
  ] as const) {
    it(`F-303: refuses a start whose ptWindow has ${name}, and stores nothing`, async () => {
      const fake = fakeDecode();
      const send = await boot(fake, "auto", { ptWindow });
      expect(replies).toContainEqual({ kind: "refused", code: "InvalidValue" });
      // The refused start stored nothing, so a valid start is still the first.
      const before = replies.length;
      send({
        kind: "start",
        module: MODULE_URL,
        defaultWindow: "auto",
        fetch: { credentials: "same-origin", headers: {}, cache: "default" },
      });
      expect(replies).toHaveLength(before);
      connect(send, 1);
      fetchStub(async () => new Response(part10("2.25.3", 1)));
      send(fetchMessage(1, 1, URL_A, 0));
      await reply(1);
      expect(fake.calls.filter((call) => call.startsWith("set_window_rules"))).toEqual(["set_window_rules:0:0"]);
    });
  }

  it("F-303: admits upper 1, the closed end of (0, 1], and passes it to the module", async () => {
    const fake = fakeDecode();
    const send = await boot(fake, "auto", { ptWindow: { upper: 1, sampleTarget: 200_000, minCount: 10 } });
    expect(replies.filter((message) => message.kind === "refused")).toEqual([]);
    connect(send, 1);
    fetchStub(async () => new Response(part10("2.25.3", 1)));
    send(fetchMessage(1, 1, URL_A, 0));
    await reply(1);
    expect(fake.calls.filter((name) => name.startsWith("set_window_rules"))).toEqual([
      "set_window_rules:0:1:1:200000:10",
    ]);
  });

  it("F-303: passes the start message's PET rule to the decode module whole", async () => {
    const fake = fakeDecode();
    const send = await boot(fake, "auto", { ptWindow: { upper: 0.995, sampleTarget: 200_000, minCount: 10 } });
    connect(send, 1);
    fetchStub(async () => new Response(part10("2.25.3", 1)));
    send(fetchMessage(1, 1, URL_A, 0));
    await reply(1);
    expect(fake.calls.filter((name) => name.startsWith("set_window_rules"))).toEqual([
      "set_window_rules:0:1:0.995:200000:10",
    ]);
  });
});

describe("F-300 AC16, a trap poisons this worker only", () => {
  it("posts the trap, posts nothing on the port, and calls no export afterwards", async () => {
    const fake = fakeDecode({ trapOnDecode: 2 });
    const send = await boot(fake);
    const frames = connect(send, 1);
    fetchStub(async () => new Response(part10("2.25.3", 2)));
    send(fetchMessage(1, 1, URL_A, 0));
    expect((await reply(1)).ok).toBe(true);
    send(fetchMessage(2, 1, URL_A, 1));
    await vi.waitFor(() => expect(replies.some((r) => r.kind === "trap")).toBe(true));
    const calls = fake.calls.length;
    send(fetchMessage(3, 1, URL_A, 0));
    send({ kind: "release", id: 4 });
    await vi.waitFor(() => expect(replies.filter((r) => r.kind === "trap")).toHaveLength(3));
    expect(fake.calls).toHaveLength(calls);
    expect(frames).toHaveLength(1);
    expect(replies.some((r) => r.kind === "fetched" && r.id === 2)).toBe(false);
  });
});

describe("F-300 review pass 1, DP1 and DP3, a body belongs to its port and request", () => {
  it("DP1: refuses port 2's decode once port 1's fetch restaged the slot, and posts nothing on port 2", async () => {
    const send = await boot(fakeDecode());
    connect(send, 1);
    const port2 = connect(send, 2);
    fetchStub(async () => new Response(part10("2.25.9", 1)));
    send({
      kind: "stage",
      id: 1,
      portId: 2,
      body: part10("2.25.4", 1),
      boundary: "",
      study: "2.25.1",
      series: "2.25.2",
      instance: "2.25.4",
    });
    expect((await reply(1, "staged")).ok).toBe(true);
    send(fetchMessage(2, 1, URL_A, 0));
    expect((await reply(2)).ok).toBe(true);
    send({ kind: "decode", id: 3, portId: 2, generation: 3, stage: 1, frame: 0, index: 0, epoch: 1 });
    const decoded = await reply(3, "decoded");
    expect(decoded.ok).toBe(false);
    expect(decoded.code).toBe("not-staged");
    await new Promise((resolve) => setTimeout(resolve, 20));
    expect(port2).toHaveLength(0);
  });

  it("decodes the body a port's own stage request put there, and refuses another request id", async () => {
    const send = await boot(fakeDecode());
    const port2 = connect(send, 2);
    send({
      kind: "stage",
      id: 1,
      portId: 2,
      body: part10("2.25.4", 1),
      boundary: "",
      study: "2.25.1",
      series: "2.25.2",
      instance: "2.25.4",
    });
    expect((await reply(1, "staged")).ok).toBe(true);
    send({ kind: "decode", id: 2, portId: 2, generation: 2, stage: 9, frame: 0, index: 0, epoch: 1 });
    expect((await reply(2, "decoded")).code).toBe("not-staged");
    send({ kind: "decode", id: 3, portId: 2, generation: 3, stage: 1, frame: 0, index: 0, epoch: 1 });
    expect((await reply(3, "decoded")).ok).toBe(true);
    await vi.waitFor(() => expect(port2).toHaveLength(1));
    expect((port2[0] as unknown as { generation: number }).generation).toBe(3);
  });

  it("DP3: makes no network request for a fetch posted after its port's disconnect", async () => {
    const send = await boot(fakeDecode());
    const port1 = connect(send, 1);
    const fetched = fetchStub(async () => new Response(part10("2.25.3", 1)));
    send({ kind: "disconnect", portId: 1 });
    send(fetchMessage(1, 1, URL_A, 0));
    // Refused at once: the port is gone before any queued work runs.
    expect(replies).toContainEqual({ kind: "refused", id: 1, portId: 1, generation: 1, code: "InvalidValue" });
    await new Promise((resolve) => setTimeout(resolve, 20));
    expect(fetched.count()).toBe(0);
    expect(port1).toHaveLength(0);
    expect(replies.some((r) => r.id === 1 && r.ok === true)).toBe(false);
  });
});

/**
 * F-325. An all-exact frame's wire.
 *
 * The decode proves the admission in the same call that writes the samples,
 * and this worker sends the u16 words with `sampleFormat` naming them and
 * `meta.bytes` their own length. The facts record keeps the f32 length the
 * decode returned, so the render worker can check the word count against
 * the extent. A frame whose decode reports no u16 wire travels as f32 and
 * says so.
 */
describe("F-325, an all-exact frame travels as u16 words", () => {
  it("posts half the f32 wire, named u16, with the facts length unchanged", async () => {
    const fake = fakeDecode({ u16: true });
    const send = await boot(fake);
    const frames = connect(send, 1);
    fetchStub(async () => new Response(part10("2.25.3", 1)));
    send(fetchMessage(1, 1, URL_A, 0));
    expect((await reply(1)).ok).toBe(true);
    await vi.waitFor(() => expect(frames).toHaveLength(1));
    const frame = frames[0] as PortFrame;
    expect(frame.sampleFormat).toBe("u16");
    expect(frame.meta.bytes).toBe(SAMPLE_BYTES / 2);
    expect(frame.buffer.byteLength).toBe(SAMPLE_BYTES / 2);
    const words = new Uint16Array(frame.buffer);
    expect(Array.from(words.slice(0, 3))).toEqual([0, 1, 2]);
    // The facts still name the extent, which is what the render worker
    // checks the word count against: two words per pixel.
    const facts = readFrameFacts(frame.facts);
    expect(facts?.columns).toBe(COLUMNS);
    expect(facts?.rows).toBe(ROWS);
    expect(frame.meta.bytes).toBe(COLUMNS * ROWS * 2);
  });

  it("posts the f32 wire, named f32, when the decode reports no u16 wire", async () => {
    const fake = fakeDecode();
    const send = await boot(fake);
    const frames = connect(send, 1);
    fetchStub(async () => new Response(part10("2.25.3", 1)));
    send(fetchMessage(1, 1, URL_A, 0));
    expect((await reply(1)).ok).toBe(true);
    await vi.waitFor(() => expect(frames).toHaveLength(1));
    const frame = frames[0] as PortFrame;
    expect(frame.sampleFormat).toBe("f32");
    expect(frame.meta.bytes).toBe(SAMPLE_BYTES);
    expect(frame.buffer.byteLength).toBe(SAMPLE_BYTES);
    expect(firstSample(frame)).toBe(0);
  });

  it("falls back to the f32 wire when the reported u16 length is not half the f32 one", async () => {
    // 26 bytes is even, so the parity rule passes, but it is not the 24
    // bytes of half the f32 wire. A u16 wire of that length would be
    // refused by the render worker's own rule, so the decode worker sends
    // the f32 samples instead.
    const fake = fakeDecode({ u16: true, u16Len: SAMPLE_BYTES / 2 + 2 });
    const send = await boot(fake);
    const frames = connect(send, 1);
    fetchStub(async () => new Response(part10("2.25.3", 1)));
    send(fetchMessage(1, 1, URL_A, 0));
    expect((await reply(1)).ok).toBe(true);
    await vi.waitFor(() => expect(frames).toHaveLength(1));
    const frame = frames[0] as PortFrame;
    expect(frame.sampleFormat).toBe("f32");
    expect(frame.meta.bytes).toBe(SAMPLE_BYTES);
    expect(frame.buffer.byteLength).toBe(SAMPLE_BYTES);
  });
});

describe("F-325, the body read scratch", () => {
  it("is dropped with the body, so a release keeps no copy of the largest body read", async () => {
    const fake = fakeDecode();
    const send = await boot(fake);
    connect(send, 1);
    const big = part10(`2.25.9${"9".repeat(4096)}`, 1);
    const small = part10("2.25.8", 1);
    fetchStub(async (url) => new Response(url === URL_A ? big : small));
    // The scratch is the only Uint8Array the read slices from offset 0 to the
    // body's length, so each such slice reports the scratch's own size.
    const scratchSizes: number[] = [];
    const subarray = Uint8Array.prototype.subarray;
    vi.spyOn(Uint8Array.prototype, "subarray").mockImplementation(function (
      this: Uint8Array,
      begin?: number,
      end?: number,
    ) {
      if (begin === 0 && end === small.byteLength) scratchSizes.push(this.byteLength);
      return subarray.call(this, begin, end);
    });

    try {
      send(fetchMessage(1, 1, URL_A, 0));
      expect((await reply(1)).ok).toBe(true);
      // Tagged with the one port served, so the body goes with that port.
      send({ kind: "release", id: 2, portId: 1 });
      expect((await reply(2, "released")).released).toBe(true);
      send(fetchMessage(3, 1, URL_B, 0));
      expect((await reply(3)).ok).toBe(true);

      expect(scratchSizes.length).toBeGreaterThan(0);
      for (const size of scratchSizes) expect(size).toBe(small.byteLength);
    } finally {
      vi.restoreAllMocks();
    }
  });

  it("is dropped by a purge even when a refused stage left nothing to release", async () => {
    const fake = fakeDecode();
    const send = await boot(fake);
    connect(send, 1);
    // Not a Part 10 body, so the stage refuses it and nothing stays staged.
    const big = new TextEncoder().encode(`NOT|${"9".repeat(4096)}|1`).slice().buffer;
    const small = part10("2.25.8", 1);
    fetchStub(async (url) => new Response(url === URL_A ? big : small));
    const scratchSizes: number[] = [];
    const subarray = Uint8Array.prototype.subarray;
    vi.spyOn(Uint8Array.prototype, "subarray").mockImplementation(function (
      this: Uint8Array,
      begin?: number,
      end?: number,
    ) {
      if (begin === 0 && end === small.byteLength) scratchSizes.push(this.byteLength);
      return subarray.call(this, begin, end);
    });
    try {
      send(fetchMessage(1, 1, URL_A, 0));
      await vi.waitFor(() => expect(replies.some((r) => r.id === 1)).toBe(true));
      send({ kind: "release", id: 2 });
      expect((await reply(2, "released")).released).toBe(false);
      send(fetchMessage(3, 1, URL_B, 0));
      expect((await reply(3)).ok).toBe(true);

      expect(scratchSizes.length).toBeGreaterThan(0);
      for (const size of scratchSizes) expect(size).toBe(small.byteLength);
    } finally {
      vi.restoreAllMocks();
    }
  });
});
