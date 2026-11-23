/** CPU consumer controls, not WebCodecs or native HTTP acceptance. */
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { FolderVideoWorker } from "./video-folder.worker.js";
import type { FolderVideoModule, FolderVideoWorkerResponse } from "./video-folder.worker.js";
import type { FolderVideoWorkerCommand } from "./video-folder.worker.js";

const DEST = { file: "a.b", page: "0123456789abcdef0123456789abcdef", slot: 2 } as const;
const WANT = { ...DEST, sample: 3, epoch: 7, issue: 41 } as const;
const ENCODED = new Uint8Array([11, 22, 33, 44]);
type Upload = Parameters<FolderVideoModule["video_open_folder"]>[4];
function bytes(value: unknown): Uint8Array { return new TextEncoder().encode(JSON.stringify(value)); }
function accepted(epoch = 7): Uint8Array { return bytes({ accepted: true, code: 0, epoch, metadata: { samples: 60 } }); }
function settlement(code = 0, message = "the native folder show refused"): Uint8Array {
  return bytes(code === 0 ? { accepted: true, code: 0 } : { accepted: false, code, error: message });
}
function held<T>() {
  let resolve!: (value: T) => void, reject!: (value: unknown) => void;
  const promise = new Promise<T>((yes, no) => { resolve = yes; reject = no; });
  return { promise, resolve, reject };
}
function stream(body: BodyInit | null = ENCODED, length = 4): Response {
  return new Response(body, { headers: { "Content-Length": String(length),
    "X-Ocelli-Video-Uid": "1.2.840.10008.1.2.4.102", "X-Ocelli-Video-Bits-Stored": "8" } });
}
function planes(sample: number, slot: number, issue: number, epoch = 7): ArrayBuffer {
  const buffer = new ArrayBuffer(60), view = new DataView(buffer);
  view.setUint32(0, 0x3146564f, true); view.setUint32(4, 1, true); view.setBigUint64(8, BigInt(issue), true);
  view.setUint32(16, slot, true); view.setUint32(20, sample, true); view.setUint32(24, 1, true);
  view.setUint32(28, 4, true); view.setUint32(32, 2, true); view.setUint32(36, 12, true); view.setUint32(40, epoch, true);
  new Uint8Array(buffer, 48).fill(123); return buffer;
}
function acknowledge(init?: RequestInit): Response {
  const headers = new Headers(init?.headers);
  return new Response(JSON.stringify({ file: headers.get("X-Ocelli-File"), page: headers.get("X-Ocelli-Page"),
    slot: Number(headers.get("X-Ocelli-Video-Slot")), issue: Number(headers.get("X-Ocelli-Video-Issue")),
    sample: Number(headers.get("X-Ocelli-Frame")), epoch: Number(headers.get("X-Ocelli-Video-Epoch")) }));
}
function boot(fetcher?: typeof fetch) {
  const messages: FolderVideoWorkerResponse[] = [], callbacks: Upload[] = [];
  const memory = new WebAssembly.Memory({ initial: 1 });
  let ticket = 0, serial = 0;
  const module: FolderVideoModule = {
    memory, commit_frame: vi.fn(() => { throw new Error("Folder cannot commit RGB in wasm"); }),
    alloc: vi.fn(() => { ticket = ++serial; return 64; }), bulk_ticket: vi.fn(() => ticket),
    release_bulk: vi.fn((owned: number) => { if (owned !== ticket || owned === 0) return 0; ticket = 0; return 1; }),
    video_release: vi.fn(),
    video_open_folder: vi.fn(async (_ticket, length, uid, bitsStored, callback) => {
      expect(Array.from(new Uint8Array(memory.buffer, 64, length))).toEqual(Array.from(ENCODED));
      expect(uid).toBe("1.2.840.10008.1.2.4.102"); expect(bitsStored).toBe(8);
      ticket = 0; callbacks.push(callback); return accepted();
    }),
    video_show_folder: vi.fn(async (sample, slot, issue) => {
      try { return await callbacks.at(-1)!(planes(sample, slot, issue)) ? settlement() : settlement(9); }
      catch { return settlement(9); }
    }),
  };
  const transport = vi.fn<typeof fetch>(fetcher ?? ((url, init) => Promise.resolve(url === "/video-stream" ? stream() : acknowledge(init))));
  const worker = new FolderVideoWorker(module, message => messages.push(message), transport);
  return { worker, module, messages, callbacks, transport };
}
function opened(messages: FolderVideoWorkerResponse[]) {
  return messages.filter(message => message.type === "folderOpened");
}
function shown(messages: FolderVideoWorkerResponse[]) {
  return messages.filter(message => message.type === "folderShown");
}

describe("Folder worker source and want lifetimes", () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => vi.useRealTimers());

  it("calls the default worker fetch transport without a controller receiver", async () => {
    const fixture = boot();
    const receiverSensitiveFetch: typeof fetch = async function (this: unknown, input, init) {
      expect(this).toBeUndefined();
      return String(input) === "/video-stream" ? stream() : acknowledge(init);
    };
    vi.stubGlobal("fetch", receiverSensitiveFetch);
    const messages: FolderVideoWorkerResponse[] = [];
    const worker = new FolderVideoWorker(fixture.module, message => messages.push(message));
    try {
      await worker.open(1, DEST);
      expect(opened(messages)).toMatchObject([{ id: 1, ok: true, epoch: 7 }]);
      await worker.show(2, WANT);
      expect(shown(messages)).toMatchObject([{ id: 2, ok: true }]);
    } finally {
      worker.close();
      vi.unstubAllGlobals();
    }
  });

  it("fetches native encoded bytes itself and sends only scalar/upload status to its page", async () => {
    const { worker, module, messages, transport } = boot();
    await worker.open(1, DEST);
    expect(opened(messages)).toMatchObject([{ id: 1, ok: true, code: 0, epoch: 7, destination: DEST }]);
    expect(transport.mock.calls[0]?.[0]).toBe("/video-stream");
    expect(transport.mock.calls[0]?.[1]?.headers).toEqual({ "X-Ocelli-File": DEST.file, "X-Ocelli-Page": DEST.page });
    await worker.show(2, WANT);
    expect(shown(messages)).toEqual([{ type: "folderShown", id: 2, want: WANT, ok: true, code: 0 }]);
    expect(transport.mock.calls[1]?.[0]).toBe("/video-frame");
    expect(module.commit_frame).not.toHaveBeenCalled();
    expect(messages.every(message => !("buffer" in message) && !("planes" in message))).toBe(true);
    expect(vi.getTimerCount()).toBe(0);
  });

  it("repeated same-index native misses always ask the shared producer for a new upload", async () => {
    const { worker, module, transport } = boot();
    await worker.open(1, DEST); await worker.show(2, WANT);
    await worker.show(3, { ...WANT, issue: 42 });
    expect(module.video_show_folder).toHaveBeenCalledTimes(2);
    expect(transport.mock.calls.filter(call => call[0] === "/video-frame")).toHaveLength(2);
  });

  it("an old callback cannot label a replacement source even if its opaque epoch is identical", async () => {
    const { worker, module, callbacks, messages, transport } = boot();
    await worker.open(1, DEST); const old = callbacks[0]!;
    const replacement = { ...DEST, file: "a.c" };
    await worker.open(2, replacement);
    const native = held<Uint8Array>();
    vi.mocked(module.video_show_folder).mockReturnValueOnce(native.promise);
    const current = worker.show(3, { ...WANT, file: replacement.file, issue: 42 });
    const calls = transport.mock.calls.length;
    // Every header scalar matches B. Only A's immutable callback destination
    // distinguishes this stale copy from B's currently awaited production.
    await expect(old(planes(3, 2, 42))).rejects.toMatchObject({ code: 16 });
    expect(transport.mock.calls).toHaveLength(calls);
    await expect(callbacks[1]!(planes(3, 2, 42))).resolves.toBe(true);
    native.resolve(settlement()); await current;
    expect(shown(messages).at(-1)).toMatchObject({ id: 3, ok: true, want: { file: "a.c" } });
  });

  it("a source replacement releases before retrieving or installing the new source", async () => {
    const events: string[] = [];
    const { worker, module } = boot((url, init) => {
      events.push(String(url)); return Promise.resolve(url === "/video-stream" ? stream() : acknowledge(init));
    });
    vi.mocked(module.video_release).mockImplementation(() => { events.push("release"); });
    await worker.open(1, DEST); await worker.open(2, { ...DEST, file: "a.c" });
    expect(events).toEqual(["release", "/video-stream", "release", "/video-stream"]);
  });

  it("close settles a held retrieval once and discards its late response without any native input", async () => {
    const pending = held<Response>(); let cancelled = 0;
    const response = new Response(new ReadableStream<Uint8Array>({ cancel() { cancelled++; } }),
      { headers: stream().headers });
    const reader = vi.spyOn(response.body!, "getReader");
    const { worker, module, messages } = boot(() => pending.promise);
    const opening = worker.open(1, DEST); worker.close(); await opening;
    expect(opened(messages)).toMatchObject([{ id: 1, ok: false, code: 17 }]);
    pending.resolve(response); await vi.advanceTimersByTimeAsync(0);
    expect(reader).not.toHaveBeenCalled(); expect(cancelled).toBe(1);
    expect(module.alloc).not.toHaveBeenCalled(); expect(module.video_open_folder).not.toHaveBeenCalled();
    expect(opened(messages)).toHaveLength(1);
  });

  it("close cancels an already held stream reader independently of ignored HTTP abort", async () => {
    let cancelled = 0;
    const response = new Response(new ReadableStream<Uint8Array>({ cancel() { cancelled++; } }),
      { headers: stream().headers });
    const { worker, module, messages } = boot(() => Promise.resolve(response));
    const opening = worker.open(1, DEST);
    await vi.advanceTimersByTimeAsync(0); expect(response.body?.locked).toBe(true);
    worker.close(); await opening; await vi.advanceTimersByTimeAsync(0);
    expect(cancelled).toBe(1); expect(response.body?.locked).toBe(false);
    expect(opened(messages)).toMatchObject([{ code: 17, ok: false }]);
    expect(module.alloc).not.toHaveBeenCalled();
  });

  it("held native support cannot adopt after close or rebind a newer callback", async () => {
    const native = held<Uint8Array>(), { worker, module, messages, callbacks } = boot();
    vi.mocked(module.video_open_folder).mockImplementationOnce((_ticket, _length, _uid, _bits, callback) => {
      callbacks.push(callback); return native.promise;
    });
    const opening = worker.open(1, DEST); await vi.advanceTimersByTimeAsync(0);
    expect(module.video_open_folder).toHaveBeenCalledTimes(1);
    worker.close(); native.resolve(accepted()); await opening;
    expect(opened(messages)).toMatchObject([{ code: 17, ok: false }]);
    await expect(callbacks[0]!(planes(3, 2, 41))).rejects.toMatchObject({ code: 16 });
    expect(module.release_bulk).toHaveBeenCalledWith(1);
  });

  it("newer opening supersedes held native support and its old reply stays retired", async () => {
    const native = held<Uint8Array>(), { worker, module, messages } = boot();
    vi.mocked(module.video_open_folder).mockImplementationOnce(() => native.promise);
    const first = worker.open(1, DEST); await vi.advanceTimersByTimeAsync(0);
    await worker.open(2, { ...DEST, file: "a.c" });
    native.resolve(accepted(8)); await first;
    expect(opened(messages)).toMatchObject([{ id: 1, ok: false, code: 16 }, { id: 2, ok: true, epoch: 7 }]);
    await worker.show(3, { ...WANT, file: "a.c", issue: 42 });
    expect(shown(messages).at(-1)).toMatchObject({ ok: true, want: { file: "a.c", epoch: 7 } });
  });

  it("invalid destination does not release or replace the accepted source", async () => {
    const { worker, module, messages } = boot(); await worker.open(1, DEST);
    const releases = vi.mocked(module.video_release).mock.calls.length;
    await expect(worker.open(2, { ...DEST, file: "PRIVATE VALUE" })).rejects.toMatchObject({ code: 0 });
    expect(module.video_release).toHaveBeenCalledTimes(releases);
    await worker.show(3, WANT); expect(shown(messages).at(-1)).toMatchObject({ ok: true });
  });

  it.each(["short", "long", "missinglength", "baduid", "badtendepth"] as const)(
    "rejects unusable native stream %s before bulk allocation and releases reader", async variant => {
      const response = stream(variant === "short" ? new Uint8Array([1]) : variant === "long" ? new Uint8Array(5) : ENCODED);
      if (variant === "missinglength") response.headers.delete("Content-Length");
      if (variant === "baduid") response.headers.set("X-Ocelli-Video-Uid", "PRIVATE VALUE");
      if (variant === "badtendepth") response.headers.set("X-Ocelli-Video-Bits-Stored", "08");
      const { worker, module, messages } = boot(() => Promise.resolve(response));
      await worker.open(1, DEST);
      expect(opened(messages)).toMatchObject([{ ok: false, code: 0 }]);
      expect(module.alloc).not.toHaveBeenCalled(); expect(module.video_open_folder).not.toHaveBeenCalled();
      expect(response.body?.locked).toBe(false);
    });

  it("releases a matching unconsumed native input on rejection and a later open recovers", async () => {
    const { worker, module, messages } = boot();
    vi.mocked(module.video_open_folder).mockRejectedValueOnce(new Error("PRIVATE NATIVE DETAILS"));
    await worker.open(1, DEST);
    expect(opened(messages)).toMatchObject([{ ok: false, code: 0, error: "the folder video source could not be opened" }]);
    expect(module.release_bulk).toHaveBeenCalledWith(1);
    await worker.open(2, DEST);
    expect(opened(messages).at(-1)).toMatchObject({ ok: true, epoch: 7 });
  });

  it("same-epoch wrong file, old issue and changed equal issue do not retire a valid held upload", async () => {
    const pending = held<Response>();
    const { worker, module, messages } = boot((url) => Promise.resolve(url === "/video-stream" ? stream() : pending.promise));
    await worker.open(1, DEST);
    const current = worker.show(2, WANT); await vi.advanceTimersByTimeAsync(0);
    await worker.show(3, { ...WANT, file: "a.c" });
    await worker.show(4, { ...WANT, issue: 40 }); await worker.show(5, { ...WANT, sample: 4 });
    await expect(worker.show(6, { ...WANT, issue: 0 })).rejects.toMatchObject({ code: 0 });
    expect(module.video_show_folder).toHaveBeenCalledTimes(1);
    expect(shown(messages)).toMatchObject([{ id: 3, code: 16 }, { id: 4, code: 16 }, { id: 5, code: 16 }]);
    pending.resolve(new Response(JSON.stringify(WANT))); await current;
    expect(shown(messages).at(-1)).toMatchObject({ id: 2, ok: true });
  });

  it("supersession settles the old show once even when its upload ignores abort", async () => {
    const pending = held<Response>(); let uploads = 0;
    const { worker, messages } = boot((url, init) => Promise.resolve(url === "/video-stream" ? stream()
      : ++uploads === 1 ? pending.promise : acknowledge(init)));
    await worker.open(1, DEST);
    const old = worker.show(2, WANT); await vi.advanceTimersByTimeAsync(0);
    await worker.show(3, { ...WANT, issue: 42, sample: 4 }); await old;
    expect(shown(messages)).toMatchObject([{ id: 2, ok: false, code: 16 }, { id: 3, ok: true, want: { issue: 42 } }]);
    pending.resolve(new Response(JSON.stringify(WANT))); await vi.advanceTimersByTimeAsync(0);
    expect(shown(messages)).toHaveLength(2); expect(vi.getTimerCount()).toBe(0);
  });

  it("upload timeout reports its complete captured tuple and its own static show refusal", async () => {
    const pending = held<Response>();
    const { worker, messages } = boot(url => url === "/video-stream" ? Promise.resolve(stream()) : pending.promise);
    await worker.open(1, DEST); const show = worker.show(2, WANT);
    await vi.advanceTimersByTimeAsync(15000); await show;
    expect(messages.filter(message => message.type === "folderUploadTimeout")).toEqual([
      { type: "folderUploadTimeout", want: WANT, reason: "upload-timeout" },
    ]);
    expect(shown(messages)).toMatchObject([{ id: 2, ok: false, code: 9, error: "the folder video upload timed out" }]);
    pending.resolve(new Response(JSON.stringify(WANT))); await vi.advanceTimersByTimeAsync(0);
    expect(shown(messages)).toHaveLength(1); expect(vi.getTimerCount()).toBe(0);
  });

  it.each([17, 0])("release or terminal error%s settles the held upload and late native status only once", async code => {
    const pending = held<Response>();
    const { worker, messages } = boot(url => url === "/video-stream" ? Promise.resolve(stream()) : pending.promise);
    await worker.open(1, DEST); const show = worker.show(2, WANT);
    await vi.advanceTimersByTimeAsync(0); worker.close(code); await show;
    expect(shown(messages)).toMatchObject([{ id: 2, code, ok: false }]);
    pending.reject(new Error("PRIVATE LATE TRANSPORT")); await vi.advanceTimersByTimeAsync(30000);
    expect(shown(messages)).toHaveLength(1); expect(vi.getTimerCount()).toBe(0);
    await worker.show(3, WANT); expect(shown(messages).at(-1)).toMatchObject({ code });
  });

  it("uses the native operation-local refusal while unrelated global errors change", async () => {
    const { worker, module, messages } = boot();
    const globals = { video_error: vi.fn(() => "wrong older show"), video_error_code: vi.fn(() => 16) };
    Object.assign(module, globals);
    vi.mocked(module.video_show_folder).mockResolvedValue(settlement(7, "the copied format is unsupported"));
    await worker.open(1, DEST); await worker.show(2, WANT);
    expect(shown(messages)).toMatchObject([{ id: 2, ok: false, code: 7, error: "the copied format is unsupported" }]);
    expect(globals.video_error).not.toHaveBeenCalled(); expect(globals.video_error_code).not.toHaveBeenCalled();
  });

  it("two occupied slots keep distinct module and upload owners", async () => {
    const pending = held<Response>();
    const first = boot(url => url === "/video-stream" ? Promise.resolve(stream()) : pending.promise), second = boot();
    await first.worker.open(1, DEST); await second.worker.open(1, { ...DEST, slot: 3 });
    const old = first.worker.show(2, WANT); await vi.advanceTimersByTimeAsync(0);
    await second.worker.show(2, { ...WANT, slot: 3, sample: 5 });
    first.worker.close(); await old;
    expect(shown(first.messages)).toMatchObject([{ code: 17 }]);
    expect(shown(second.messages)).toMatchObject([{ ok: true, want: { slot: 3, sample: 5 } }]);
    expect(second.module.video_show_folder).toHaveBeenCalledTimes(1);
    pending.resolve(new Response(JSON.stringify(WANT))); await vi.advanceTimersByTimeAsync(0);
    expect(vi.getTimerCount()).toBe(0);
  });
  it("close settles held native support without waiting for its response", async () => {
    const native = held<Uint8Array>(), { worker, module, messages } = boot();
    vi.mocked(module.video_open_folder).mockReturnValueOnce(native.promise);
    const opening = worker.open(1, DEST); await vi.advanceTimersByTimeAsync(0);
    worker.close();
    await opening;
    expect(opened(messages)).toMatchObject([{ id: 1, ok: false, code: 17 }]);
    expect(module.release_bulk).toHaveBeenCalledWith(1);
    native.resolve(accepted()); await vi.advanceTimersByTimeAsync(0);
    expect(opened(messages)).toHaveLength(1);
  });

  it("cache-hit retarget settles the old upload16 without another native show or release", async () => {
    const pending = held<Response>(); let uploads = 0;
    const { worker, module, messages, transport } = boot((url, init) => Promise.resolve(url === "/video-stream" ? stream()
      : ++uploads === 1 ? pending.promise : acknowledge(init)));
    try {
      await worker.open(1, DEST);
      const old = worker.show(2, WANT); await vi.advanceTimersByTimeAsync(0);
      const releases = vi.mocked(module.video_release).mock.calls.length;
      const current = { ...WANT, issue: 42 };
      worker.retarget(3, current);
      expect(shown(messages)).toMatchObject([{ id: 2, code: 16, ok: false }]);
      expect(messages.at(-1)).toEqual({ type: "folderRetargeted", id: 3, want: current, ok: true, code: 0 });
      expect(module.video_show_folder).toHaveBeenCalledTimes(1);
      expect(module.video_release).toHaveBeenCalledTimes(releases);
      expect(module.commit_frame).not.toHaveBeenCalled();
      expect(transport.mock.calls[1]?.[1]?.signal?.aborted).toBe(true);
      expect(vi.getTimerCount()).toBe(0);
      await old;
      pending.resolve(new Response(JSON.stringify(WANT))); await vi.advanceTimersByTimeAsync(0);
      expect(shown(messages)).toHaveLength(1);
      await worker.show(4, WANT);
      expect(shown(messages).at(-1)).toMatchObject({ id: 4, code: 16, ok: false });
      expect(module.video_show_folder).toHaveBeenCalledTimes(1);
      await worker.show(5, current);
      expect(shown(messages).at(-1)).toMatchObject({ id: 5, ok: true, want: current });
      expect(module.video_show_folder).toHaveBeenCalledTimes(2);
    } finally { worker.close(); }
  });

  it("retarget cancels a held acknowledgement reader and its timer", async () => {
    let cancellations = 0;
    const response = new Response(new ReadableStream<Uint8Array>({ cancel() { cancellations++; } }));
    const { worker, messages } = boot(url => Promise.resolve(url === "/video-stream" ? stream() : response));
    try {
      await worker.open(1, DEST);
      const old = worker.show(2, WANT); await vi.advanceTimersByTimeAsync(0);
      expect(response.body?.locked).toBe(true);
      worker.retarget(3, { ...WANT, issue: 42 }); await old; await vi.advanceTimersByTimeAsync(0);
      expect(shown(messages)).toMatchObject([{ id: 2, code: 16 }]);
      expect(cancellations).toBe(1); expect(response.body?.locked).toBe(false);
      expect(vi.getTimerCount()).toBe(0);
    } finally { worker.close(); }
  });

  it("an old closed-copy callback cannot become the newer retarget's upload owner", async () => {
    const oldNative = held<Uint8Array>(), nextNative = held<Uint8Array>();
    const { worker, module, messages, callbacks, transport } = boot();
    try {
      await worker.open(1, DEST);
      vi.mocked(module.video_show_folder).mockReturnValueOnce(oldNative.promise);
      const old = worker.show(2, WANT);
      const next = { ...WANT, issue: 42 };
      worker.retarget(3, next);
      const calls = transport.mock.calls.length;
      await expect(callbacks[0]!(planes(3, 2, 41))).rejects.toMatchObject({ code: 16 });
      expect(transport.mock.calls).toHaveLength(calls);
      vi.mocked(module.video_show_folder).mockReturnValueOnce(nextNative.promise);
      const current = worker.show(4, next);
      // Same source, slot, epoch and sample, only the old captured issue differs.
      await expect(callbacks[0]!(planes(3, 2, 41))).rejects.toMatchObject({ code: 16 });
      expect(transport.mock.calls).toHaveLength(calls);
      await expect(callbacks[0]!(planes(3, 2, 42))).resolves.toBe(true);
      nextNative.resolve(settlement()); await current;
      oldNative.resolve(settlement(9)); await old;
      expect(shown(messages)).toMatchObject([{ id: 2, code: 16 }, { id: 4, ok: true, want: next }]);
      expect(vi.getTimerCount()).toBe(0);
    } finally { worker.close(); oldNative.resolve(settlement(9)); nextNative.resolve(settlement(9)); }
  });

  it("lower, changed-equal and foreign retargets preserve the live valid show", async () => {
    const pending = held<Response>();
    const { worker, module, messages } = boot(url => Promise.resolve(url === "/video-stream" ? stream() : pending.promise));
    try {
      await worker.open(1, DEST);
      const current = worker.show(2, WANT); await vi.advanceTimersByTimeAsync(0);
      const invalid = [{ ...WANT, issue: 40 }, { ...WANT, sample: 4 },
        { ...WANT, file: "a.c", issue: 42 }, { ...WANT, page: "1123456789abcdef0123456789abcdef", issue: 42 },
        { ...WANT, slot: 3, issue: 42 }, { ...WANT, epoch: 8, issue: 42 }];
      invalid.forEach((want, index) => worker.retarget(index + 3, want));
      expect(messages.filter(message => message.type === "folderRetargeted")).toMatchObject(
        invalid.map(() => ({ ok: false, code: 16 })));
      expect(shown(messages)).toHaveLength(0); expect(module.video_show_folder).toHaveBeenCalledTimes(1);
      expect(() => worker.retarget(10, { ...WANT, issue: 0 })).toThrow();
      expect(() => worker.retarget(0, { ...WANT, issue: 42 })).toThrow();
      expect(shown(messages)).toHaveLength(0); expect(vi.getTimerCount()).toBe(1);
      pending.resolve(new Response(JSON.stringify(WANT))); await current;
      expect(shown(messages)).toMatchObject([{ id: 2, ok: true }]);
    } finally { worker.close(); }
  });

  it("retarget snapshots its complete tuple and an identical retry stays no-decode", async () => {
    const { worker, module, messages } = boot();
    try {
      await worker.open(1, DEST);
      const want = { ...WANT, issue: Number(WANT.issue) };
      worker.retarget(2, want); want.issue = 1;
      worker.retarget(3, WANT);
      const replies = messages.filter(message => message.type === "folderRetargeted");
      expect(replies).toEqual([2, 3].map(id => ({ type: "folderRetargeted", id, want: WANT, ok: true, code: 0 })));
      expect(Object.isFrozen(replies[0]?.want)).toBe(true);
      expect(module.video_show_folder).not.toHaveBeenCalled();
      await worker.show(4, { ...WANT, issue: 40 });
      expect(shown(messages).at(-1)).toMatchObject({ code: 16 });
    } finally { worker.close(); }
  });

  it.each([17, 0])("retarget preserves released/terminal refusal%s without touching native work", async code => {
    const { worker, module, messages } = boot(); worker.close(code);
    const releases = vi.mocked(module.video_release).mock.calls.length;
    worker.retarget(1, WANT);
    expect(messages).toEqual([{ type: "folderRetargeted", id: 1, want: WANT, ok: false, code,
      error: code === 17 ? "the folder worker was released" : "the folder worker failed" }]);
    expect(module.video_show_folder).not.toHaveBeenCalled(); expect(module.video_release).toHaveBeenCalledTimes(releases);
  });

  it("retarget in one worker does not cancel the other slot's upload", async () => {
    const a = held<Response>(), b = held<Response>();
    const first = boot(url => Promise.resolve(url === "/video-stream" ? stream() : a.promise));
    const second = boot(url => Promise.resolve(url === "/video-stream" ? stream() : b.promise));
    try {
      await first.worker.open(1, DEST); await second.worker.open(1, { ...DEST, slot: 3 });
      const old = first.worker.show(2, WANT), otherWant = { ...WANT, slot: 3 };
      const other = second.worker.show(2, otherWant); await vi.advanceTimersByTimeAsync(0);
      first.worker.retarget(3, { ...WANT, issue: 42 });
      expect(shown(first.messages)).toMatchObject([{ code: 16 }]); expect(shown(second.messages)).toHaveLength(0);
      expect(vi.getTimerCount()).toBe(1);
      b.resolve(new Response(JSON.stringify(otherWant))); await other; await old;
      expect(shown(second.messages)).toMatchObject([{ id: 2, ok: true, want: otherWant }]);
      expect(vi.getTimerCount()).toBe(0);
    } finally { first.worker.close(); second.worker.close(); a.resolve(new Response(JSON.stringify(WANT))); }
  });

});

describe("production worker Folder dispatch", () => {
  const MODULE_URL = "/test/stub/folder_video_wasm.js";
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => { vi.useRealTimers(); vi.unstubAllGlobals(); });

  async function realm(initialisation?: Promise<{ memory: WebAssembly.Memory }>) {
    vi.resetModules();
    const fixture = boot(), messages: FolderVideoWorkerResponse[] = [];
    const listeners = new Map<string, (() => void)[]>();
    const self = {
      onmessage: null as ((event: MessageEvent<FolderVideoWorkerCommand>) => void) | null,
      postMessage: (message: FolderVideoWorkerResponse) => { messages.push(message); },
      addEventListener: (type: string, listener: () => void) => {
        const list = listeners.get(type) ?? []; list.push(listener); listeners.set(type, list);
      },
    };
    const forbidden = vi.fn(() => { throw new Error("Folder must not bind, convert, query or publish a library canvas"); });
    const namespace = {
      ...fixture.module,
      default: vi.fn(() => initialisation ?? Promise.resolve({ memory: fixture.module.memory })),
      install_panic_hook: vi.fn(), ocelli_version: vi.fn(() => "0.1.0"),
      bindCpuCanvas: forbidden, resizeCpuCanvas: forbidden, publishCpuColor: forbidden,
      publishCpuConvertedRgb: forbidden, apply_commands: forbidden, copy_state: forbidden,
      video_open: forbidden, video_open_input: forbidden, video_show: forbidden, video_query: forbidden,
      video_error: forbidden, video_error_code: forbidden, video_metadata: forbidden, drain_events: forbidden,
    };
    vi.doMock(MODULE_URL, () => namespace);
    vi.stubGlobal("self", self); vi.stubGlobal("fetch", fixture.transport);
    await import("./video.worker.js");
    const send = (command: FolderVideoWorkerCommand): void => {
      self.onmessage?.(new MessageEvent("message", { data: command }));
    };
    return { ...fixture, messages, listeners, namespace, forbidden, send };
  }

  it("starts the real worker without any canvas and dispatches its native Folder open/show route", async () => {
    const worker = await realm();
    worker.send({ type: "folderStart", moduleUrl: MODULE_URL });
    await vi.waitFor(() => expect(worker.messages.some(message => message.type === "folderReady")).toBe(true));
    worker.send({ type: "folderOpen", id: 1, destination: DEST });
    await vi.waitFor(() => expect(opened(worker.messages).at(-1)).toMatchObject({ id: 1, ok: true }));
    worker.send({ type: "folderShow", id: 2, want: WANT });
    await vi.waitFor(() => expect(shown(worker.messages).at(-1)).toMatchObject({ id: 2, ok: true }));
    expect(worker.namespace.default).toHaveBeenCalledTimes(1);
    expect(worker.module.video_open_folder).toHaveBeenCalledTimes(1);
    expect(worker.module.video_show_folder).toHaveBeenCalledTimes(1);
    expect(worker.forbidden).not.toHaveBeenCalled();
    worker.send({ type: "folderRelease", id: 3 });
    expect(worker.messages.at(-1)).toEqual({ type: "folderReleased", id: 3 });
    expect(vi.getTimerCount()).toBe(0);
  });

  it("an actual worker error retires an owned held upload without a late revival", async () => {
    const worker = await realm(), pending = held<Response>();
    worker.transport.mockImplementation(url => url === "/video-stream" ? Promise.resolve(stream()) : pending.promise);
    worker.send({ type: "folderStart", moduleUrl: MODULE_URL });
    await vi.waitFor(() => expect(worker.messages.some(message => message.type === "folderReady")).toBe(true));
    worker.send({ type: "folderOpen", id: 1, destination: DEST });
    await vi.waitFor(() => expect(opened(worker.messages).at(-1)).toMatchObject({ ok: true }));
    worker.send({ type: "folderShow", id: 2, want: WANT });
    await vi.waitFor(() => expect(worker.transport.mock.calls.filter(call => call[0] === "/video-frame")).toHaveLength(1));
    for (const handler of worker.listeners.get("error") ?? []) handler();
    expect(shown(worker.messages)).toMatchObject([{ id: 2, code: 0, ok: false }]);
    pending.resolve(new Response(JSON.stringify(WANT))); await vi.advanceTimersByTimeAsync(0);
    expect(shown(worker.messages)).toHaveLength(1);
    worker.send({ type: "folderShow", id: 3, want: WANT });
    expect(worker.messages.at(-1)).toMatchObject({ type: "folderCommandFailed", id: 3, code: 0 });
    expect(worker.forbidden).not.toHaveBeenCalled(); expect(vi.getTimerCount()).toBe(0);
  });

  it("release during actual module startup prevents a late ready or canvas binding", async () => {
    const init = held<{ memory: WebAssembly.Memory }>(), worker = await realm(init.promise);
    worker.send({ type: "folderStart", moduleUrl: MODULE_URL });
    await vi.waitFor(() => expect(worker.namespace.default).toHaveBeenCalledTimes(1));
    worker.send({ type: "folderRelease", id: 1 });
    expect(worker.messages).toEqual([{ type: "folderReleased", id: 1 }]);
    init.resolve({ memory: worker.module.memory });
    await vi.waitFor(() => expect(worker.module.video_release).toHaveBeenCalledTimes(1));
    expect(worker.messages).toHaveLength(1); expect(worker.forbidden).not.toHaveBeenCalled();
  });
  it("actual worker retarget dispatch retires an owned upload without a native cache-hit show", async () => {
    const worker = await realm(), pending = held<Response>();
    worker.transport.mockImplementation(url => Promise.resolve(url === "/video-stream" ? stream() : pending.promise));
    worker.send({ type: "folderStart", moduleUrl: MODULE_URL });
    await vi.waitFor(() => expect(worker.messages.some(message => message.type === "folderReady")).toBe(true));
    worker.send({ type: "folderOpen", id: 1, destination: DEST });
    await vi.waitFor(() => expect(opened(worker.messages).at(-1)).toMatchObject({ ok: true }));
    worker.send({ type: "folderShow", id: 2, want: WANT });
    await vi.waitFor(() => expect(worker.transport.mock.calls.filter(call => call[0] === "/video-frame")).toHaveLength(1));
    const releases = vi.mocked(worker.module.video_release).mock.calls.length;
    const want = { ...WANT, issue: 42 };
    worker.send({ type: "folderRetarget", id: 3, want });
    expect(worker.messages.at(-1)).toEqual({ type: "folderRetargeted", id: 3, want, ok: true, code: 0 });
    expect(shown(worker.messages)).toMatchObject([{ id: 2, code: 16 }]);
    expect(worker.module.video_show_folder).toHaveBeenCalledTimes(1);
    expect(worker.module.video_release).toHaveBeenCalledTimes(releases);
    expect(worker.forbidden).not.toHaveBeenCalled();
    pending.resolve(new Response(JSON.stringify(WANT))); await vi.advanceTimersByTimeAsync(0);
    expect(shown(worker.messages)).toHaveLength(1); expect(vi.getTimerCount()).toBe(0);
    worker.send({ type: "folderRetarget", id: 4, want: { ...WANT, issue: 0 } });
    expect(worker.messages.at(-1)).toMatchObject({ type: "folderCommandFailed", id: 4, code: 0 });
    worker.send({ type: "folderRelease", id: 5 });
  });

});
