/** CPU owners and transport controls. No WebCodecs, native HTTP or paint claims. */
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { FolderVideoPage, folderVideoInterval } from "./video-folder-page.js";
import type { FolderVideoSourceDescription, FolderVideoTarget } from "./video-folder-page.js";
import type { FolderVideoWorkerCommand } from "./video-folder.worker.js";
import type { FolderVideoTuple } from "./video-folder.js";
const PAGE = "0123456789abcdef0123456789abcdef";
function held<T>() {
  let resolve!: (value: T) => void;
  const promise = new Promise<T>(yes => { resolve = yes; });
  return { promise, resolve };
}
function source(file = "a.b", extra: Partial<FolderVideoSourceDescription> = {}): FolderVideoSourceDescription {
  return { producer: "webcodecs", photometric: "YBR_PARTIAL_420", file, page: PAGE, samples: 4, timescale: 1000, pts: ["9223372036854775000", "9223372036854775001", "9223372036854775005", "9223372036854775014"],
    codedSize: { width: 4, height: 2 }, visibleSize: { width: 4, height: 2 }, container: "Mp4", codec: "avc1.64001f",
    audio: false, interlaced: false, colour: null, sourceIcc: false, bitsStored: 8,
    diagnostics: { declaredFrames: 1, declaredRows: 2, declaredColumns: 4, frameCountDisagrees: true, dimensionsDisagree: false },
    ...extra };
}
function target(sample = 0, extra: Partial<FolderVideoTarget> = {}): FolderVideoTarget {
  return { cell: 0, file: "a.b", sample, purpose: "render", current: () => true, ...extra };
}
function json(value: unknown): Response { return new Response(JSON.stringify(value)); }
function required(): Response { return new Response(null, { status: 409, headers: { "X-Ocelli-Error": "video-frame-required" } }); }
function tuple(init?: RequestInit): FolderVideoTuple {
  const h = new Headers(init?.headers);
  return { file: h.get("X-Ocelli-File")!, page: h.get("X-Ocelli-Page")!, slot: Number(h.get("X-Ocelli-Video-Slot")),
    sample: Number(h.get("X-Ocelli-Frame")), issue: Number(h.get("X-Ocelli-Video-Issue")), epoch: Number(h.get("X-Ocelli-Video-Epoch")) };
}
class FakeWorker {
  static all: FakeWorker[] = [];
  static holdNewRetarget = false;
  readonly messages: FolderVideoWorkerCommand[] = [];
  readonly listeners = new Map<string, Set<(event: { data: unknown }) => void>>();
  terminated = false;
  holdRetarget = FakeWorker.holdNewRetarget;
  holdShow = false;
  throwPost = false;
  constructor(readonly url: URL, readonly options: WorkerOptions) { FakeWorker.all.push(this); }
  addEventListener(type: string, listener: (event: { data: unknown }) => void): void {
    let rows = this.listeners.get(type); if (rows === undefined) { rows = new Set(); this.listeners.set(type, rows); } rows.add(listener);
  }
  removeEventListener(type: string, listener: (event: { data: unknown }) => void): void { this.listeners.get(type)?.delete(listener); }
  emit(data: unknown): void { for (const listener of this.listeners.get("message") ?? []) listener({ data }); }
  terminal(): void { for (const listener of this.listeners.get("error") ?? []) listener({ data: null }); }
  postMessage(command: FolderVideoWorkerCommand): void {
    if (this.throwPost) throw new Error("synthetic post failure");
    this.messages.push(command);
    queueMicrotask(() => {
      if (this.terminated) return;
      if (command.type === "folderStart") this.emit({ type: "folderReady", version: "test" });
      if (command.type === "folderOpen") this.emit({ type: "folderOpened", id: command.id, destination: command.destination,
        ok: true, code: 0, epoch: 7, metadata: new Uint8Array([123, 125]) });
      if (command.type === "folderRetarget" && !this.holdRetarget) this.answer(command);
      if (command.type === "folderShow" && !this.holdShow) this.answer(command);
    });
  }
  answer(command: Extract<FolderVideoWorkerCommand, { type: "folderShow" | "folderRetarget" }>, overrides = {}): void {
    this.emit({ type: command.type === "folderShow" ? "folderShown" : "folderRetargeted", id: command.id,
      want: command.want, ok: true, code: 0, ...overrides });
  }
  terminate(): void { this.terminated = true; }
}
function boot(handler?: (url: string, init?: RequestInit) => Promise<Response>) {
  const wants: FolderVideoTuple[] = [], releases: { page: string; slot: number; issue: number }[] = [];
  let hit = false;
  const fetcher = vi.fn<typeof fetch>(async (input, init) => {
    const url = String(input), h = new Headers(init?.headers);
    if (handler !== undefined) return await handler(url, init);
    if (url === "/video-source") return json(source(h.get("X-Ocelli-File")!));
    if (url === "/video-want") { const want = tuple(init); wants.push(want); return json({ ...want, hit }); }
    if (url === "/video-release") {
      const release = { page: h.get("X-Ocelli-Page")!, slot: Number(h.get("X-Ocelli-Video-Slot")), issue: Number(h.get("X-Ocelli-Video-Issue")) };
      releases.push(release); return json(release);
    }
    throw new Error("unexpected route");
  });
  const page = new FolderVideoPage(PAGE, undefined, fetcher);
  pages.push(page);
  return { page, fetcher, wants, releases, setHit: (value: boolean) => { hit = value; } };
}
const pages: FolderVideoPage[] = [];
async function until(predicate: () => boolean): Promise<void> {
  for (let i = 0; i < 200; i++) { if (predicate()) return; await new Promise(resolve => setTimeout(resolve, 0)); }
  throw new Error("controlled boundary was not reached");
}
function commands(worker: FakeWorker, type: FolderVideoWorkerCommand["type"]): FolderVideoWorkerCommand[] {
  return worker.messages.filter(command => command.type === type);
}
beforeEach(() => { FakeWorker.all = []; FakeWorker.holdNewRetarget = false; vi.stubGlobal("Worker", FakeWorker); });
afterEach(async () => { pages.splice(0).forEach(page => page.close()); await Promise.resolve(); vi.unstubAllGlobals(); });

describe("private Folder page owners", () => {
  it("calls the browser fetch transport without a controller receiver", async () => {
    const receiverSensitiveFetch: typeof fetch = async function (this: unknown, input, init) {
      expect(this).toBeUndefined();
      expect(String(input)).toBe("/video-source");
      expect(init?.method).toBe("POST");
      return json(source("a.b"));
    };
    vi.stubGlobal("fetch", receiverSensitiveFetch);
    const page = new FolderVideoPage(PAGE);
    pages.push(page);
    expect((await page.describe("a.b")).samples).toBe(4);
  });
  it("preserves the owned worker's named pixel-format refusal for the page", async () => {
    FakeWorker.holdNewRetarget = true;
    const { page } = boot(), pending = page.ensure(target());
    const message = "the decoder produced a pixel format outside I420, NV12 and I420P10, which this build converts";
    const refused = expect(pending).rejects.toMatchObject({ code: 7, reason: "video-worker-refused", message });
    await until(() => FakeWorker.all[0] !== undefined && commands(FakeWorker.all[0], "folderRetarget").length === 1);
    const worker = FakeWorker.all[0]!;
    worker.holdShow = true;
    worker.answer(worker.messages.find(command => command.type === "folderRetarget")! as Extract<FolderVideoWorkerCommand, { type: "folderRetarget" }>);
    await until(() => commands(worker, "folderShow").length === 1);
    const show = worker.messages.find(command => command.type === "folderShow")! as Extract<FolderVideoWorkerCommand, { type: "folderShow" }>;
    worker.emit({ type: "folderShown", id: show.id, want: show.want, ok: false, code: 7, error: message });
    await refused;
  });
  it("keeps native sample facts immutable and exact i64 timing independent of declared frame count", async () => {
    const { page } = boot(), facts = await page.describe("a.b");
    expect(facts.samples).toBe(4); expect(facts.diagnostics.declaredFrames).toBe(1);
    expect(Object.isFrozen(facts.pts)).toBe(true); expect(Object.isFrozen(facts.visibleSize)).toBe(true);
    expect(folderVideoInterval(facts, 0, 1)).toBe(1);
    expect(folderVideoInterval(facts, 3, 0, true)).toBe(9);
    expect(folderVideoInterval(facts, 2, 0, true)).toBe(4);
    expect(folderVideoInterval(facts, 1, 1, true)).toBeNull();
    expect(folderVideoInterval({ ...facts, pts: ["0", "1", "1", "0"] }, 3, 0, true)).toBeNull();
    expect(folderVideoInterval({ ...facts, pts: ["0", "9223372036854775807", "0", "0"] }, 0, 1)).toBeNull();
    expect(folderVideoInterval({ ...facts, timescale: null }, 0, 1)).toBeNull();
  });
  it("rejects malformed source facts without workers or decoded caches", async () => {
    for (const patch of [{ pts: ["-0", "1", "2", "3"] }, { pts: ["9223372036854775808", "1", "2", "3"] },
      { samples: 5 }, { timescale: 0 }, { file: "c.d" }]) {
      const { page } = boot(async () => json({ ...source(), ...patch }));
      await expect(page.describe("a.b")).rejects.toMatchObject({ code: 0 });
    }
    expect(FakeWorker.all).toHaveLength(0);
  });
  it("preserves only named native refusal and canonical unsupported matrix value", async () => {
    for (const [raw, matrix] of [["9", 9], ["65535", 65535], ["09", null], ["65536", null]] as const) {
      const { page } = boot(async () => new Response("arbitrary untrusted body", { status: 400,
        headers: { "X-Ocelli-Error": "video-colour", "X-Ocelli-Video-Matrix": raw } }));
      await expect(page.describe("a.b")).rejects.toMatchObject({ code: 5, reason: "video-colour", status: 400, matrix,
        message: matrix === null ? "video-colour" : `matrix_coefficients ${matrix} is unsupported` });
    }
    const { page } = boot(async () => new Response(null, { status: 400, headers: { "X-Ocelli-Error": "video-not-video" } }));
    await expect(page.describe("a.b")).rejects.toMatchObject({ reason: "video-not-video", status: 400 });
  });
  it("shares source fetch without letting one caller abort the other", async () => {
    const response = held<Response>(), { page, fetcher } = boot(async () => response.promise), abort = new AbortController();
    const first = page.describe("a.b", abort.signal), second = page.describe("a.b");
    abort.abort(); await expect(first).rejects.toMatchObject({ code: 16 });
    response.resolve(json(source())); await expect(second).resolves.toMatchObject({ samples: 4 });
    expect(fetcher).toHaveBeenCalledTimes(1);
  });
  it("cancels a late source response on forget without taking a reader", async () => {
    const response = held<Response>(), cancel = vi.fn(async () => {}), getReader = vi.fn();
    const { page } = boot(async () => response.promise), pending = page.describe("a.b");
    await until(() => true); page.forget("a.b"); await expect(pending).rejects.toMatchObject({ code: 16 });
    response.resolve({ status: 200, body: { cancel, getReader } } as unknown as Response);
    await until(() => cancel.mock.calls.length === 1); expect(getReader).not.toHaveBeenCalled();
  });
  it("retargets before native want, shows only misses and gives each cell its own worker", async () => {
    const { page, wants, setHit } = boot();
    const first = await page.ensure(target());
    expect(first.want).toMatchObject({ issue: 1, epoch: 7, slot: 0 });
    const worker = FakeWorker.all[0]!;
    expect(worker.options).toEqual({ type: "module" }); expect(worker.url.pathname.endsWith("/video.worker.js")).toBe(true);
    expect(worker.messages.map(message => message.type)).toEqual(["folderStart", "folderOpen", "folderRetarget", "folderShow"]);
    setHit(true); await page.ensure(target());
    expect(commands(worker, "folderRetarget")).toHaveLength(2); expect(commands(worker, "folderShow")).toHaveLength(1);
    await page.ensure(target(1, { cell: 8, purpose: "trial" }));
    expect(FakeWorker.all).toHaveLength(2); expect(wants.at(-1)).toMatchObject({ slot: 8, issue: 1 });
  });
  it("retargets the same worker and epoch when a seek follows the aborted show's microtasks", async () => {
    const { page, releases, setHit } = boot();
    const first = await page.ensure(target()), worker = FakeWorker.all[0]!, abort = new AbortController();
    worker.holdShow = true;
    const obsolete = page.ensure(target(1, { signal: abort.signal }));
    await until(() => commands(worker, "folderShow").length === 2);
    abort.abort();
    await expect(obsolete).rejects.toMatchObject({ code: 16 });

    // As in twoCellsAndLateCopy, the viewer qualifies its next seek
    // asynchronously and has no speculative work left in the queue.
    setHit(true);
    const next = await page.ensure(target(2));
    await new Promise(resolve => setTimeout(resolve, 0));
    expect(next.want).toMatchObject({ sample: 2, epoch: first.want.epoch, issue: 3 });
    expect(FakeWorker.all).toHaveLength(1);
    expect(commands(worker, "folderRetarget").at(-1)).toMatchObject({ want: next.want });
    expect(worker.terminated).toBe(false);
    expect(releases).toEqual([]);
  });
  it("leaves an active replacement turn to release the old source", async () => {
    const { page, releases, fetcher } = boot(), description = held<Response>();
    const defaultFetch = fetcher.getMockImplementation()!;
    fetcher.mockImplementation((input, init) => String(input) === "/video-source" &&
      new Headers(init?.headers).get("X-Ocelli-File") === "c.d" ? description.promise : defaultFetch(input, init));
    await page.ensure(target());
    const worker = FakeWorker.all[0]!, abort = new AbortController();
    worker.holdShow = true;
    const obsolete = page.ensure(target(1, { signal: abort.signal }));
    await until(() => commands(worker, "folderShow").length === 2);
    abort.abort();
    await expect(obsolete).rejects.toMatchObject({ code: 16 });

    const next = page.ensure(target(2, { file: "c.d" }));
    await new Promise(resolve => setTimeout(resolve, 0));
    const releasedDuringDescription = worker.terminated || releases.length !== 0;
    description.resolve(json(source("c.d")));
    const replacement = await next;
    expect(releasedDuringDescription).toBe(false);
    expect(worker.terminated).toBe(true);
    expect(releases.map(release => release.issue)).toEqual([3]);
    expect(replacement.want).toMatchObject({ file: "c.d", issue: 4 });
  });
  it("revokes an aborted show's worker and native slot when the cell stays idle", async () => {
    const { page, releases } = boot();
    await page.ensure(target());
    const worker = FakeWorker.all[0]!, abort = new AbortController();
    worker.holdShow = true;
    const obsolete = page.ensure(target(1, { signal: abort.signal }));
    await until(() => commands(worker, "folderShow").length === 2);
    abort.abort();
    await expect(obsolete).rejects.toMatchObject({ code: 16 });
    await new Promise(resolve => setTimeout(resolve, 0));
    expect(worker.terminated).toBe(true);
    expect(releases).toEqual([{ page: PAGE, slot: 0, issue: 3 }]);
  });
  it("does not release a newer pending want when an older upload times out", async () => {
    const { page, releases, wants } = boot(); await page.ensure(target());
    const worker = FakeWorker.all[0]!, old = wants[0]!; worker.holdRetarget = true;
    const pending = page.ensure(target(1));
    await until(() => commands(worker, "folderRetarget").length === 2);
    worker.emit({ type: "folderUploadTimeout", want: old, reason: "upload-timeout" });
    await new Promise(resolve => setTimeout(resolve, 0));
    expect(releases).toHaveLength(0);
    const current = worker.messages.at(-1)!;
    if (current.type !== "folderRetarget") throw new Error("expected held retarget");
    worker.answer(current); await pending;
    worker.emit({ type: "folderUploadTimeout", want: wants.at(-1), reason: "upload-timeout" });
    await until(() => releases.length === 1); expect(releases[0]!.issue).toBe(3);
  });
  it("rejects mismatched worker tuples before native want and consumer work", async () => {
    const { page, wants } = boot(); await page.ensure(target());
    const worker = FakeWorker.all[0]!; worker.holdRetarget = true;
    const pending = page.ensure(target(1)); await until(() => commands(worker, "folderRetarget").length === 2);
    const command = worker.messages.at(-1)!;
    if (command.type !== "folderRetarget") throw new Error("expected held retarget");
    worker.answer(command, { want: { ...command.want, sample: 3 } });
    await expect(pending).rejects.toMatchObject({ code: 0 }); expect(wants).toHaveLength(1);
  });
  it("preserves issue high water across release and file replacement with reused native epoch", async () => {
    const { page, wants, releases } = boot(); await page.ensure(target()); const old = FakeWorker.all[0]!;
    await page.release(0); await page.ensure(target(1));
    expect(wants.map(want => want.issue)).toEqual([1, 3]); expect(old.terminated).toBe(true);
    await page.ensure(target(2, { file: "c.d" }));
    expect(releases.map(release => release.issue)).toEqual([2, 4]);
    expect(wants.at(-1)).toMatchObject({ file: "c.d", epoch: 7, issue: 5 });
  });
  it("holds a cell turn through consumer response headers", async () => {
    const { page, wants } = boot(), response = held<Response>();
    const first = page.request(target(), async () => response.promise); await until(() => wants.length === 1);
    const second = page.ensure(target(1)); await new Promise(resolve => setTimeout(resolve, 0));
    expect(wants).toHaveLength(1); response.resolve(new Response("first")); await first; await second;
    expect(wants.map(want => want.sample)).toEqual([0, 1]);
  });
  it("bounds auxiliary queue at seven and keeps only newest foreground", async () => {
    const { page, wants } = boot(), response = held<Response>();
    const active = page.request(target(), async () => response.promise); await until(() => wants.length === 1);
    const auxiliary = Array.from({ length: 7 }, () => page.ensure(target(2, { purpose: "prefetch" })));
    await expect(page.ensure(target(2, { purpose: "tile" }))).rejects.toMatchObject({ code: 14 });
    const old = page.ensure(target(1)); const latest = page.ensure(target(3));
    await expect(old).rejects.toMatchObject({ code: 16 });
    response.resolve(new Response()); await active; await latest; await Promise.all(auxiliary);
    expect(wants.slice(0, 2).map(want => want.sample)).toEqual([0, 3]);
  });
  it("preempts an auxiliary producer without waiting for an ignored consumer fetch", async () => {
    const { page, wants } = boot(), response = held<Response>();
    const auxiliary = page.request(target(0, { purpose: "tile" }), async () => response.promise);
    await until(() => wants.length === 1); const render = page.ensure(target(3));
    await expect(auxiliary).rejects.toMatchObject({ code: 16 }); await render;
    expect(wants.at(-1)!.sample).toBe(3);
    const cancel = vi.fn(async () => {}); response.resolve({ body: { cancel } } as unknown as Response);
    await until(() => cancel.mock.calls.length === 1);
  });
  it("tries painted readout held data without creating a worker or retiring a render", async () => {
    const { page } = boot(), send = vi.fn(async () => new Response("held"));
    await page.request(target(1, { purpose: "readout" }), send);
    expect(FakeWorker.all).toHaveLength(0); expect(send).toHaveBeenCalledTimes(1);
    const heldResponse = held<Response>(); const render = page.request(target(), async () => heldResponse.promise);
    await until(() => FakeWorker.all.length === 1 && commands(FakeWorker.all[0]!, "folderShow").length === 1);
    const next = page.ensure(target(3)); await page.request(target(0, { purpose: "measure" }), send);
    heldResponse.resolve(new Response()); await render; await next;
    expect(commands(FakeWorker.all[0]!, "folderShow")).toHaveLength(2);
  });
  it("restores missing painted readout below queued foreground and retries consumer only once", async () => {
    const { page, wants } = boot(), hold = held<Response>();
    const active = page.request(target(), async () => hold.promise); await until(() => wants.length === 1);
    const render = page.ensure(target(3)); const send = vi.fn(async () => required());
    const read = page.request(target(1, { purpose: "readout" }), send);
    await until(() => send.mock.calls.length === 1); hold.resolve(new Response());
    await active; await render; expect((await read).status).toBe(409);
    expect(wants.map(want => want.sample)).toEqual([0, 3, 1, 1]); expect(send).toHaveBeenCalledTimes(3);
  });
  it("does not restore historical missing or gone frames and never gives DOM repost authority", async () => {
    for (const status of [409, 410]) {
      const { page } = boot();
      await expect(page.request(target(1, { purpose: "measure", heldOnly: true }), async () => status === 409 ? required() : new Response(null, { status })))
        .rejects.toMatchObject({ code: 21, status: null });
    }
    expect(FakeWorker.all).toHaveLength(0);
  });
  it("cancels held native read and worker waits on release", async () => {
    const { page } = boot(), response = held<Response>();
    const read = page.request(target(0, { purpose: "readout" }), async () => response.promise);
    await page.release(0); await expect(read).rejects.toMatchObject({ code: 17 });
    const first = await page.ensure(target()); const worker = FakeWorker.all[0]!; worker.holdRetarget = true;
    const pending = page.ensure(target(1)); await until(() => commands(worker, "folderRetarget").length === 2);
    await page.release(0); await expect(pending).rejects.toMatchObject({ code: 17 });
    worker.emit({ type: "folderUploadTimeout", want: first.want, reason: "upload-timeout" });
    expect(worker.terminated).toBe(true); response.resolve(new Response());
  });
  it("settles terminal worker failure with code zero and excludes late replies", async () => {
    const { page, releases } = boot(); await page.ensure(target()); const worker = FakeWorker.all[0]!;
    worker.holdRetarget = true; const pending = page.ensure(target(1));
    await until(() => commands(worker, "folderRetarget").length === 2); worker.terminal();
    await expect(pending).rejects.toMatchObject({ code: 0 }); expect(worker.terminated).toBe(true);
    await until(() => releases.length === 1); await page.ensure(target(2)); expect(FakeWorker.all).toHaveLength(2);
  });
  it("reserves foreground ordering before getter reentry", async () => {
    const { page, wants } = boot(), response = held<Response>();
    const active = page.request(target(), async () => response.promise); await until(() => wants.length === 1);
    let inner: Promise<unknown> | undefined;
    const outerTarget = target(1); Object.defineProperty(outerTarget, "sample", { get: () => { inner = page.ensure(target(3)); return 1; } });
    await expect(page.ensure(outerTarget)).rejects.toMatchObject({ code: 16 });
    response.resolve(new Response()); await active; await inner; expect(wants.at(-1)!.sample).toBe(3);
  });
  it("does not let a late higher release acknowledgement overwrite a subsequent want", async () => {
    const release = held<Response>(), wants: FolderVideoTuple[] = [];
    const { page } = boot(async (url, init) => {
      if (url === "/video-source") return json(source());
      if (url === "/video-release") return release.promise;
      const want = tuple(init); wants.push(want); return json({ ...want, hit: true });
    });
    await page.ensure(target()); const oldWorker = FakeWorker.all[0]!;
    const releasing = page.release(0); const observedRelease = releasing.catch(failure => failure);
    await page.ensure(target(1)); expect(wants.at(-1)!.issue).toBe(3);
    release.resolve(json({ page: PAGE, slot: 0, issue: 2 }));
    expect(await observedRelease).toMatchObject({ code: 16 });
    oldWorker.emit({ type: "folderUploadTimeout", want: wants[0], reason: "upload-timeout" });
    await page.ensure(target(2)); expect(wants.at(-1)!.issue).toBe(4);
  });
  it("rejects a mismatched native want echo without calling show", async () => {
    const { page } = boot(async (url, init) => url === "/video-source" ? json(source())
      : json({ ...tuple(init), hit: false, epoch: 8 }));
    await expect(page.ensure(target())).rejects.toMatchObject({ code: 0 });
    expect(commands(FakeWorker.all[0]!, "folderShow")).toHaveLength(0);
  });
  it("cancels and unlocks an owned source reader held at its next read", async () => {
    const next = held<ReadableStreamReadResult<Uint8Array>>();
    const cancel = vi.fn(async () => { next.resolve({ done: true, value: undefined }); }), releaseLock = vi.fn(), read = vi.fn(() => next.promise);
    const response = { status: 200, body: { getReader: () => ({ read, cancel, releaseLock }) } } as unknown as Response;
    const { page } = boot(async () => response), pending = page.describe("a.b");
    await until(() => read.mock.calls.length === 1); page.close();
    await expect(pending).rejects.toMatchObject({ code: 16 }); expect(cancel).toHaveBeenCalledTimes(1); await until(() => releaseLock.mock.calls.length === 1);
    await expect(page.ensure(target())).rejects.toMatchObject({ code: 17 });
  });
  it("keeps a successful response body readable after ending the producer turn", async () => {
    const { page } = boot(); let transportSignal: AbortSignal | undefined;
    const response = await page.request(target(), async (_file, signal) => { transportSignal = signal; return new Response("body"); });
    await page.ensure(target(1)); expect(transportSignal?.aborted).toBe(false); expect(await response.text()).toBe("body");
  });
  it("removes aborted queued auxiliaries before enforcing the bound", async () => {
    const { page, wants } = boot(), response = held<Response>(), abort = new AbortController();
    const active = page.request(target(), async () => response.promise); await until(() => wants.length === 1);
    const obsolete = page.ensure(target(1, { purpose: "prefetch", signal: abort.signal })); abort.abort();
    await expect(obsolete).rejects.toMatchObject({ code: 16 });
    const pending = Array.from({ length: 7 }, () => page.ensure(target(2, { purpose: "tile" })));
    response.resolve(new Response()); await active; await Promise.all(pending);
    expect(wants.some(want => want.sample === 1)).toBe(false);
  });
  it("forgets only the matching source and leaves another cell's worker active", async () => {
    const { page } = boot(); await page.ensure(target()); await page.ensure(target(1, { file: "c.d", cell: 1 }));
    const [first, second] = FakeWorker.all; page.forget("a.b");
    expect(first!.terminated).toBe(true); expect(second!.terminated).toBe(false);
    await page.ensure(target(2, { file: "c.d", cell: 1 })); expect(FakeWorker.all).toHaveLength(2);
  });

  it("keeps all stream rows above the DOM expansion limit", async () => {
    const pts = Array.from({ length: 65537 }, (_, index) => String(index));
    const { page } = boot(async () => json({ ...source(), samples: pts.length, pts }));
    const facts = await page.describe("a.b"); expect(facts.samples).toBe(65537); expect(facts.pts).toHaveLength(65537);
    expect(folderVideoInterval(facts, 65535, 65536)).toBe(1);
  });

  it("keeps native revocation alive when a newer local retarget refuses before native admission", async () => {
    const released = held<Response>(); let releaseSignal: AbortSignal | null | undefined; const wants: FolderVideoTuple[] = [];
    const { page } = boot(async (url, init) => {
      if (url === "/video-source") return json(source());
      if (url === "/video-release") { releaseSignal = init?.signal; return released.promise; }
      const want = tuple(init); wants.push(want); return json({ ...want, hit: true });
    });
    await page.ensure(target()); const releasing = page.release(0);
    const observedRelease = releasing.then(() => undefined, failure => failure);
    FakeWorker.holdNewRetarget = true; const pending = page.ensure(target(1));
    await until(() => FakeWorker.all.length === 2 && commands(FakeWorker.all[1]!, "folderRetarget").length === 1);
    const worker = FakeWorker.all[1]!, command = worker.messages.at(-1)!;
    if (command.type !== "folderRetarget") throw new Error("expected retarget");
    worker.answer(command, { ok: false, code: 7 }); await expect(pending).rejects.toMatchObject({ code: 7 });
    expect(wants).toHaveLength(1); expect(releaseSignal?.aborted).toBe(false);
    released.resolve(json({ page: PAGE, slot: 0, issue: 2 })); expect(await observedRelease).toBeUndefined();
    worker.holdRetarget = false; await page.ensure(target(2)); expect(wants.at(-1)!.issue).toBe(4);
  });
  it("bounds pending native revokers without cancelling them on further local intent", async () => {
    const heldReleases: { response: ReturnType<typeof held<Response>>; signal: AbortSignal | null | undefined; issue: number }[] = [];
    const { page } = boot(async (url, init) => {
      if (url === "/video-source") return json(source());
      if (url === "/video-release") {
        const response = held<Response>(); heldReleases.push({ response, signal: init?.signal,
          issue: Number(new Headers(init?.headers).get("X-Ocelli-Video-Issue")) }); return response.promise;
      }
      return json({ ...tuple(init), hit: true });
    });
    await page.ensure(target()); const first = page.release(0), observedFirst = first.catch(failure => failure);
    const second = page.release(0); await until(() => heldReleases.length === 2);
    await expect(page.ensure(target(1))).rejects.toMatchObject({ code: 14, reason: "video-release-pending" });
    await expect(page.release(0)).rejects.toMatchObject({ code: 14 });
    expect(heldReleases.map(release => release.issue)).toEqual([2, 3]);
    expect(heldReleases.every(release => !release.signal?.aborted)).toBe(true);
    heldReleases[1]!.response.resolve(json({ page: PAGE, slot: 0, issue: 3 })); await second;
    expect(await observedFirst).toMatchObject({ code: 16 });
    const frame = await page.ensure(target(2)); expect(frame.want.issue).toBe(4);
    heldReleases[0]!.response.resolve(json({ page: PAGE, slot: 0, issue: 2 }));
  });

  it("retains both revokers around an admitted but unacknowledged replacement want", async () => {
    const releaseReplies = new Map<number, ReturnType<typeof held<Response>>>(), wantReply = held<Response>();
    const releaseSignals: AbortSignal[] = []; let admitted: FolderVideoTuple | undefined;
    const { page } = boot(async (url, init) => {
      if (url === "/video-source") return json(source());
      if (url === "/video-release") {
        const issue = Number(new Headers(init?.headers).get("X-Ocelli-Video-Issue")), reply = held<Response>();
        releaseReplies.set(issue, reply); releaseSignals.push(init!.signal!); return reply.promise;
      }
      const want = tuple(init); if (want.issue === 1) return json({ ...want, hit: true });
      admitted = want; return wantReply.promise;
    });
    await page.ensure(target()); const release2 = page.release(0).catch(failure => failure);
    const pending = page.ensure(target(1)); const observedPending = pending.catch(failure => failure);
    await until(() => admitted !== undefined); expect(admitted!.issue).toBe(3);
    const release4 = page.release(0); await until(() => releaseReplies.has(4));
    expect(await observedPending).toMatchObject({ code: 17 });
    await expect(page.ensure(target(2))).rejects.toMatchObject({ code: 14 });
    expect(releaseSignals.every(signal => !signal.aborted)).toBe(true);
    releaseReplies.get(4)!.resolve(json({ page: PAGE, slot: 0, issue: 4 })); await release4;
    expect(await release2).toMatchObject({ code: 16 });
    releaseReplies.get(2)!.resolve(json({ page: PAGE, slot: 0, issue: 2 }));
    wantReply.resolve(json({ ...admitted, hit: true }));
  });

  describe("F-242 MPEG-2 decoded by the local process", () => {
    function nativeBoot(want: (init?: RequestInit) => Response) {
      const wants: FolderVideoTuple[] = [];
      const { page, fetcher } = boot(async (url, init) => {
        const h = new Headers(init?.headers);
        if (url === "/video-source") return json(source(h.get("X-Ocelli-File")!, { producer: "native", container: "ProgramStream", codec: null }));
        if (url === "/video-want") { wants.push(tuple(init)); return want(init); }
        if (url === "/video-release") {
          return json({ page: h.get("X-Ocelli-Page")!, slot: Number(h.get("X-Ocelli-Video-Slot")), issue: Number(h.get("X-Ocelli-Video-Issue")) });
        }
        throw new Error("unexpected route " + url);
      });
      return { page, fetcher, wants };
    }
    it("starts no worker, fetches no stream and takes the native hit", async () => {
      const { page, fetcher, wants } = nativeBoot(init => json({ ...tuple(init), hit: true }));
      const frame = await page.ensure(target(3));
      expect(FakeWorker.all).toHaveLength(0);
      expect(fetcher.mock.calls.map(call => String(call[0]))).toEqual(["/video-source", "/video-want"]);
      expect(wants).toEqual([{ file: "a.b", page: PAGE, slot: 0, sample: 3, issue: 1, epoch: 1 }]);
      expect(frame.want).toEqual(wants[0]);
      expect(frame.source.producer).toBe("native");
      expect(frame.source.container).toBe("ProgramStream");
    });
    it("refuses a native want that answers without a held frame", async () => {
      const { page } = nativeBoot(init => json({ ...tuple(init), hit: false }));
      await expect(page.ensure(target(0))).rejects.toMatchObject({ reason: "video-control-unusable" });
      expect(FakeWorker.all).toHaveLength(0);
    });
    it("names the structure an MPEG-2 decode refused and nothing else", async () => {
      const { page } = nativeBoot(() => new Response("the folder video request was refused", { status: 400,
        headers: { "X-Ocelli-Error": "video-mpeg2", "X-Ocelli-Video-Reason": "MPEG-2 picture" } }));
      await expect(page.ensure(target(0))).rejects.toMatchObject({ code: 3, reason: "video-mpeg2", status: 400, detail: "MPEG-2 picture" });
    });
    it("describes the program stream and the bare PES, and refuses an unknown producer", async () => {
      for (const container of ["ProgramStream", "BarePes"] as const) {
        const { page } = boot(async () => json(source("a.b", { container })));
        expect((await page.describe("a.b")).container).toBe(container);
      }
      const { page } = boot(async () => json({ ...source("a.b"), producer: "gpu" }));
      await expect(page.describe("a.b")).rejects.toMatchObject({ reason: "video-control-unusable" });
    });
  });
});
