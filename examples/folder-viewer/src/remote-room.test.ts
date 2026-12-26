import { afterEach, expect, it, vi } from "vitest";
import { connectRemoteRoom } from "./remote-room.js";

const id = "00000000-0000-0000-0000-000000000000";

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

it("does not deliver a response from an earlier opt-in to a replacement port", async () => {
  vi.useFakeTimers();
  let release: (response: Response) => void = () => { throw new Error("Expected an exchange to start"); };
  const held = new Promise<Response>((resolve) => { release = resolve; });
  const stale = { topic: "annotations", message: { kind: "operation", index: 1 } };
  const fresh = { topic: "annotations", message: { kind: "operation", index: 2 } };
  const epochs: number[] = [];
  vi.stubGlobal("fetch", vi.fn((url: string, request: RequestInit) => {
    if (url.endsWith("/join")) {
      return Promise.resolve(Response.json({ id, credential: "a".repeat(64), seed: { state: "state", presentation: {} } }));
    }
    if (url.endsWith("/leave")) return Promise.resolve(Response.json({}));
    const { topics } = JSON.parse(String(request.body)) as { topics: { annotations: number } };
    epochs.push(topics.annotations);
    return epochs.length === 1 ? held : Promise.resolve(Response.json({ messages: [fresh] }));
  }));
  const room = await connectRemoteRoom("https://room.example", { code: "invite", source: "digest" }, vi.fn());
  try {
    const first = room.channel("ocelli.annotations." + id);
    first.postMessage({ kind: "join" });
    await vi.advanceTimersByTimeAsync(0);
    expect(epochs).toEqual([1]);
    first.close();
    const replacement = room.channel("ocelli.annotations." + id);
    const received = vi.fn();
    replacement.onmessage = received;
    replacement.postMessage({ kind: "join" });
    release(Response.json({ messages: [stale] }));
    await vi.advanceTimersByTimeAsync(5);
    expect(epochs).toEqual([1, 2]);
    expect(received.mock.calls.map(([event]) => (event as MessageEvent).data)).toEqual([fresh.message]);
  } finally {
    room.close();
  }
});

it("paces a large annotation replay and sends live state alongside it", async () => {
  vi.useFakeTimers();
  const sent: { topic: string; message: Record<string, unknown> }[] = [];
  let largestBatch = 0;
  const fetch = vi.fn(async (url: string, request: RequestInit) => {
    if (url.endsWith("/join")) {
      return Response.json({ id, credential: "a".repeat(64), seed: { state: "state", presentation: {} } });
    }
    if (url.endsWith("/leave")) return Response.json({});
    const { messages } = JSON.parse(String(request.body)) as { messages: typeof sent };
    largestBatch = Math.max(largestBatch, messages.length);
    sent.push(...messages);
    return Response.json({ messages: [] });
  });
  vi.stubGlobal("fetch", fetch);
  const retire = vi.fn();
  const room = await connectRemoteRoom("https://room.example", { code: "invite", source: "digest" }, retire);
  try {
    const annotations = room.channel("ocelli.annotations." + id);
    const display = room.channel("ocelli.display." + id);
    const records = Array.from({ length: 300 }, (_, index) => ({ kind: "operation", index }));
    annotations.replay?.(records);
    display.postMessage({ kind: "state" });
    await vi.advanceTimersByTimeAsync(0);
    expect(sent.map(({ topic }) => topic)).toEqual(["display", "annotations"]);
    await vi.advanceTimersByTimeAsync(59_800);
    expect(sent.filter(({ topic }) => topic === "annotations").map(({ message }) => message)).toEqual(records);
    expect(largestBatch).toBeLessThanOrEqual(4);
    expect(retire).not.toHaveBeenCalled();

    annotations.replay?.(records);
    annotations.close();
    await vi.advanceTimersByTimeAsync(1000);
    expect(sent).toHaveLength(301);
  } finally {
    room.close();
  }
});
