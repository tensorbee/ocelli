import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { FolderUploadError, inspectFolderPlanes, sameFolderTuple,
  snapshotFolderTuple, startFolderUpload } from "./video-folder.js";
import type { FolderVideoTuple } from "./video-folder.js";

const WANT = { file: "a.b", page: "0123456789abcdef0123456789abcdef", slot: 2,
  issue: 2 ** 40 + 41, sample: 3, epoch: 7 } as const;

// Native wire fixture: independent explicit offsets from the approved48-byte ABI.
function planes(format = 1, target: FolderVideoTuple = WANT): ArrayBuffer {
  const payload = format === 3 ? 24 : 12, bytes = new ArrayBuffer(48 + payload), view = new DataView(bytes);
  view.setUint32(0, 0x3146564f, true); view.setUint32(4, 1, true);
  view.setBigUint64(8, BigInt(target.issue), true); view.setUint32(16, target.slot, true);
  view.setUint32(20, target.sample, true); view.setUint32(24, format, true);
  view.setUint32(28, 4, true); view.setUint32(32, 2, true);
  view.setUint32(36, payload, true); view.setUint32(40, target.epoch, true);
  new Uint8Array(bytes, 48).fill(123);
  return bytes;
}
function ack(target: FolderVideoTuple = WANT): Response {
  return new Response(JSON.stringify(target), { status: 200 });
}
function held<T>() {
  let resolve!: (value: T) => void;
  let reject!: (reason: unknown) => void;
  const promise = new Promise<T>((yes, no) => { resolve = yes; reject = no; });
  return { promise, resolve, reject };
}

describe("private folder planes envelope", () => {
  it.each([1, 2, 3])("accepts exact format%s and preserves its safe u64 issue", format => {
    expect(inspectFolderPlanes(planes(format))).toEqual({ issue: WANT.issue, slot: 2,
      sample: 3, epoch: 7, format, columns: 4, rows: 2, payloadLength: format === 3 ? 24 : 12 });
  });
  it.each([
    [0, 0], [4, 2], [16, 9], [24, 4], [28, 0], [28, 3], [28, 65538], [32, 3],
    [32, 0xffffffff], [36, 11], [40, 0], [44, 1],
  ])("rejects wrong field offset%s value%s before transport", (offset, value) => {
    const buffer = planes(); new DataView(buffer).setUint32(offset, value, true);
    expect(() => inspectFolderPlanes(buffer)).toThrow(FolderUploadError);
  });
  it("rejects truncation, trailing bytes, detached storage and unsafe or zero issue", () => {
    const buffer = planes(), trailing = new Uint8Array(buffer.byteLength + 1);
    trailing.set(new Uint8Array(buffer));
    for (const bad of [buffer.slice(0, 47), buffer.slice(0, -1), trailing.buffer]) {
      expect(() => inspectFolderPlanes(bad)).toThrow(FolderUploadError);
    }
    for (const value of [0n, 9007199254740992n]) {
      const bad = planes(); new DataView(bad).setBigUint64(8, value, true);
      expect(() => inspectFolderPlanes(bad)).toThrow(FolderUploadError);
    }
    structuredClone(buffer, { transfer: [buffer] });
    expect(() => inspectFolderPlanes(buffer)).toThrow(FolderUploadError);
  });
  it("snapshots identities once and compares complete tuples", () => {
    let reads = 0;
    const input = { ...WANT, get file() { reads++; return "a.b"; } };
    const snapshot = snapshotFolderTuple(input);
    expect(reads).toBe(1); expect(Object.isFrozen(snapshot)).toBe(true);
    expect(sameFolderTuple(snapshot, WANT)).toBe(true);
    for (const changed of [{ ...WANT, file: "a.c" }, { ...WANT, page: "0".repeat(32) },
      { ...WANT, slot: 3 }, { ...WANT, issue: WANT.issue + 1 }, { ...WANT, sample: 4 }, { ...WANT, epoch: 8 }]) {
      expect(sameFolderTuple(snapshot, changed)).toBe(false);
    }
  });
  it.each([
    { ...WANT, file: "0a.b" }, { ...WANT, file: "a.B" }, { ...WANT, file: "fffffffffffffffff.b" },
    { ...WANT, page: "A".repeat(32) }, { ...WANT, slot: 9 }, { ...WANT, issue: 0 },
    { ...WANT, issue: Number.MAX_SAFE_INTEGER + 1 }, { ...WANT, sample: 2 ** 32 }, { ...WANT, epoch: 0 },
  ])("rejects malformed tuple %#", tuple => {
    expect(() => snapshotFolderTuple(tuple)).toThrow(FolderUploadError);
  });
});

describe("private folder upload ownership", () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => vi.useRealTimers());

  it("uploads an immutable byte snapshot once and qualifies the native acknowledgement", async () => {
    const buffer = planes(); let signal: AbortSignal | undefined;
    const expectedBytes = new Uint8Array(buffer).slice();
    let sent: Parameters<typeof fetch> | undefined;
    const fetcher = vi.fn<typeof fetch>((...args) => {
      sent = args; signal = args[1]?.signal ?? undefined;
      return Promise.resolve(ack());
    });
    const timeout = vi.fn(), upload = startFolderUpload(buffer, WANT, fetcher, timeout);
    new Uint8Array(buffer).fill(0);
    await expect(upload.result).resolves.toBe(true);
    expect(sent?.[0]).toBe("/video-frame"); expect(sent?.[1]?.method).toBe("POST");
    const body = sent?.[1]?.body;
    expect(body).toBeInstanceOf(Blob);
    if (!(body instanceof Blob)) throw new Error("the plane upload did not own a Blob snapshot");
    expect(new Uint8Array(await body.arrayBuffer())).toEqual(expectedBytes);
    expect(sent?.[1]?.headers).toEqual({ "Content-Type": "application/octet-stream",
      "X-Ocelli-File": WANT.file, "X-Ocelli-Page": WANT.page, "X-Ocelli-Video-Slot": "2",
      "X-Ocelli-Video-Issue": String(WANT.issue), "X-Ocelli-Frame": "3", "X-Ocelli-Video-Epoch": "7" });
    expect(fetcher).toHaveBeenCalledTimes(1); expect(signal?.aborted).toBe(true);
    expect(vi.getTimerCount()).toBe(0); await vi.advanceTimersByTimeAsync(15000);
    expect(timeout).not.toHaveBeenCalled();
    upload.cancel(new FolderUploadError(17, "released"));
  });

  it("rejects mismatched buffer identity before any HTTP and never relabels its copy", () => {
    const fetcher = vi.fn<typeof fetch>();
    expect(() => startFolderUpload(planes(), { ...WANT, issue: WANT.issue + 1 }, fetcher))
      .toThrow(expect.objectContaining({ code: 16 }));
    expect(fetcher).not.toHaveBeenCalled(); expect(vi.getTimerCount()).toBe(0);
  });

  it.each([16, 17, 0])("owned cancellation%s settles despite ignored abort and suppresses late success", async code => {
    const transport = held<Response>(), timeout = vi.fn(); let signal: AbortSignal | undefined;
    const fetcher = vi.fn<typeof fetch>((_url, init) => { signal = init?.signal ?? undefined; return transport.promise; });
    const upload = startFolderUpload(planes(), WANT, fetcher, timeout);
    const result = upload.result.catch(error => error as FolderUploadError);
    upload.cancel(new FolderUploadError(code, "the owned upload was cancelled"));
    expect(await result).toMatchObject({ code }); expect(signal?.aborted).toBe(true);
    expect(vi.getTimerCount()).toBe(0); transport.resolve(ack());
    await vi.advanceTimersByTimeAsync(30000); expect(timeout).not.toHaveBeenCalled();
    expect(await result).toMatchObject({ code });
  });

  it.each(["success", "failure"] as const)("timeout is owned once and later ignored transport %s cannot revive it", async late => {
    const transport = held<Response>(), notices: FolderVideoTuple[] = []; let signal: AbortSignal | undefined;
    const upload = startFolderUpload(planes(), WANT, (_url, init) => {
      signal = init?.signal ?? undefined; return transport.promise;
    }, tuple => { notices.push(tuple); });
    const result = upload.result.catch(error => error as FolderUploadError);
    await vi.advanceTimersByTimeAsync(14999); expect(notices).toHaveLength(0); expect(signal?.aborted).toBe(false);
    await vi.advanceTimersByTimeAsync(1);
    expect(await result).toMatchObject({ code: 9, message: "the folder video upload timed out" });
    expect(notices).toEqual([WANT]); expect(Object.isFrozen(notices[0])).toBe(true);
    expect(signal?.aborted).toBe(true); expect(vi.getTimerCount()).toBe(0);
    if (late === "success") transport.resolve(ack()); else transport.reject(new Error("PRIVATE transport details"));
    await vi.advanceTimersByTimeAsync(30000); expect(notices).toHaveLength(1);
    expect(await result).toMatchObject({ code: 9, message: "the folder video upload timed out" });
  });

  it("a held acknowledgement body is also covered by the same settlement deadline", async () => {
    let cancelled = 0;
    const response = new Response(new ReadableStream<Uint8Array>({ cancel() { cancelled++; } }));
    const upload = startFolderUpload(planes(), WANT, () => Promise.resolve(response));
    const result = upload.result.catch(error => error as FolderUploadError);
    await vi.advanceTimersByTimeAsync(15000);
    expect(await result).toMatchObject({ message: "the folder video upload timed out" });
    await vi.advanceTimersByTimeAsync(0);
    expect(cancelled).toBe(1); expect(response.body?.locked).toBe(false);
    expect(vi.getTimerCount()).toBe(0);
  });

  it("callback notification errors cannot strand a timed out show", async () => {
    const upload = startFolderUpload(planes(), WANT, () => held<Response>().promise,
      () => { throw new Error("observer failed"); });
    const result = upload.result.catch(error => error as FolderUploadError);
    await vi.advanceTimersByTimeAsync(15000); expect(await result).toMatchObject({ code: 9 });
    expect(vi.getTimerCount()).toBe(0);
  });

  it.each([[400, 7], [409, 16], [410, 17], [413, 4], [503, 14], [500, 9]])(
    "maps native status%s to existing refusal%s without reading its error body", async (status, code) => {
      const upload = startFolderUpload(planes(), WANT, () => Promise.resolve(new Response("PRIVATE native details", { status })));
      await expect(upload.result).rejects.toMatchObject({ code, message: "the native folder video upload was refused" });
      expect(vi.getTimerCount()).toBe(0);
    });

  it.each(["wrongtuple", "extra", "array", "oversized", "invalidjson"] as const)(
    "rejects malformed native acknowledgement %s and clears ownership", async variant => {
      const value = variant === "wrongtuple" ? { ...WANT, issue: WANT.issue + 1 }
        : variant === "extra" ? { ...WANT, extra: 1 } : variant === "array" ? [WANT] : WANT;
      const body = variant === "oversized" ? " ".repeat(513) : variant === "invalidjson" ? "not JSON" : JSON.stringify(value);
      const upload = startFolderUpload(planes(), WANT, () => Promise.resolve(new Response(body)));
      await expect(upload.result).rejects.toMatchObject({ code: 0 });
      expect(vi.getTimerCount()).toBe(0);
    });

  it.each([false, true])("keeps transport exception details private, synchronous=%s", async synchronous => {
    const fetcher: typeof fetch = () => {
      if (synchronous) throw new Error("PRIVATE transport");
      return Promise.reject(new Error("PRIVATE transport"));
    };
    const upload = startFolderUpload(planes(), WANT, fetcher);
    await expect(upload.result).rejects.toMatchObject({ code: synchronous ? 0 : 9,
      message: synchronous ? "the folder video upload could not be started" : "the folder video upload transport failed" });
    expect(vi.getTimerCount()).toBe(0);
  });

  it("late ignored transport response is discarded without acquiring a reader", async () => {
    let cancelled = 0;
    const response = new Response(new ReadableStream<Uint8Array>({ cancel() { cancelled++; } }));
    const reader = vi.spyOn(response.body!, "getReader");
    const transport = held<Response>();
    const upload = startFolderUpload(planes(), WANT, () => transport.promise);
    const result = upload.result.catch(error => error as FolderUploadError);
    upload.cancel(new FolderUploadError(16, "superseded"));
    expect(await result).toMatchObject({ code: 16 });
    transport.resolve(response); await vi.advanceTimersByTimeAsync(0);
    expect(reader).not.toHaveBeenCalled(); expect(cancelled).toBe(1);
    expect(response.body?.locked).toBe(false); expect(vi.getTimerCount()).toBe(0);
  });

  it("supersession cancels an already acquired held acknowledgement independently of fetch abort", async () => {
    let cancelled = 0;
    const response = new Response(new ReadableStream<Uint8Array>({ cancel() { cancelled++; } }));
    const upload = startFolderUpload(planes(), WANT, () => Promise.resolve(response));
    const result = upload.result.catch(error => error as FolderUploadError);
    await vi.advanceTimersByTimeAsync(0); expect(response.body?.locked).toBe(true);
    upload.cancel(new FolderUploadError(16, "superseded"));
    expect(await result).toMatchObject({ code: 16 });
    await vi.advanceTimersByTimeAsync(0);
    expect(cancelled).toBe(1); expect(response.body?.locked).toBe(false);
    expect(vi.getTimerCount()).toBe(0);
  });

});
