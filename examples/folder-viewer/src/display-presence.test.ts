import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { connectDisplayPresence, type DisplayParticipant } from "./display-presence.js";
import type { DisplayPresentation } from "./display-session.js";

type Wire = Record<string, unknown>;
class Channel {
  static ports = new Set<Channel>();
  static queue: { sender: Channel; packet: Wire }[] = [];
  onmessage: ((event: { data: Wire }) => void) | null = null;

  constructor(readonly name: string) { Channel.ports.add(this); }

  postMessage(packet: Wire) { Channel.queue.push({ sender: this, packet }); }

  close() { Channel.ports.delete(this); }

  static flush() {
    for (let entry = Channel.queue.shift(); entry; entry = Channel.queue.shift()) {
      for (const port of Channel.ports) {
        if (port !== entry.sender && port.name === entry.sender.name) port.onmessage?.({ data: entry.packet });
      }
    }
  }
}

const initial: DisplayPresentation = {
  file: 0, frame: 1, series: { file: 0, frame: 0 }, center: 40, width: 400, fn: "LINEAR", invert: false,
};

function connect(room = "same-room") {
  let people: readonly DisplayParticipant[] = [];
  const changed = vi.fn((peers: readonly DisplayParticipant[]) => { people = peers; });
  const session = connectDisplayPresence(room, initial, (state) => state, changed);
  return { session, changed, people: () => people };
}

describe("display presence", () => {
  beforeEach(() => {
    Channel.ports.clear();
    Channel.queue.length = 0;
    vi.stubGlobal("BroadcastChannel", Channel);
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval", "performance"] });
  });

  afterEach(() => {
    vi.clearAllTimers();
    vi.useRealTimers();
    vi.unstubAllGlobals();
  });

  it("updates independent cursor and presentation without publishing back or duplicating participants", () => {
    const a = connect(), b = connect(), isolated = connect("other-room");
    Channel.flush();
    expect(a.people()).toHaveLength(1);
    expect(b.people()).toHaveLength(1);
    expect(isolated.people()).toHaveLength(0);
    const view = { ...initial, invert: true };
    b.session.setPresentation(view);
    b.session.setCursor({ file: 0, frame: 1, x: 20, y: 10 });
    const duplicate = Channel.queue.at(-1);
    if (!duplicate) throw new Error("cursor packet missing");
    Channel.queue.push(duplicate, duplicate);
    Channel.flush();
    expect(a.people()).toHaveLength(1);
    expect(a.people()[0]?.presentation).toEqual(view);
    expect(a.people()[0]?.cursor?.x).toBe(20);
    expect(a.changed).toHaveBeenCalledTimes(3);
    expect(b.changed).toHaveBeenCalledTimes(1);
    const accepted = a.people()[0]?.presentation;
    vi.advanceTimersByTime(2000);
    Channel.flush();
    expect(a.people()[0]?.presentation).toBe(accepted);
    expect(a.changed).toHaveBeenCalledTimes(3);
  });

  it("rejects delayed snapshots, requires a live reply after leave and starts a new identity on rejoin", () => {
    const a = connect(), b = connect();
    const delayed = Channel.queue.at(-1);
    if (!delayed) throw new Error("initial packet missing");
    Channel.flush();
    const retired = a.people()[0]?.id;
    b.session.close();
    Channel.flush();
    expect(a.people()).toHaveLength(0);
    Channel.queue.push(delayed);
    Channel.flush();
    expect(a.people()).toHaveLength(0);
    const reopened = connect();
    Channel.flush();
    expect(a.people()).toHaveLength(1);
    expect(a.people()[0]?.id).not.toBe(retired);
    expect(reopened.people()).toHaveLength(1);
  });

  it("expires a silent peer and admits a newer valid snapshot after rejecting a bad source through the caller", () => {
    let people: readonly DisplayParticipant[] = [];
    const receiver = connectDisplayPresence("same-room", initial, (state) =>
      state.presentation.file === 0 ? state : null, (next) => { people = next; });
    const sender = connect();
    Channel.flush();
    expect(people).toHaveLength(1);
    sender.session.setPresentation({ ...initial, file: 99 });
    Channel.flush();
    expect(people[0]?.presentation.file).toBe(0);
    sender.session.setPresentation({ ...initial, frame: 2 });
    Channel.flush();
    expect(people[0]?.presentation.frame).toBe(2);
    const silent = [...Channel.ports].at(-1);
    if (!silent) throw new Error("peer channel missing");
    silent.postMessage = () => {};
    vi.advanceTimersByTime(8000);
    Channel.flush();
    expect(people).toHaveLength(0);
    receiver.close();
  });

  it("rejects window values outside the native preview domain before advancing a peer", () => {
    const a = connect(), b = connect();
    Channel.flush();
    b.session.setPresentation({ ...initial, invert: true });
    const valid = Channel.queue.pop();
    if (!valid) throw new Error("presentation packet missing");
    const sequence = Number(valid.packet.sequence) + 50;
    for (const presentation of [
      { ...initial, width: 0.5 },
      { ...initial, width: Number.MIN_VALUE, fn: "SIGMOID" },
      { ...initial, center: Number.MAX_VALUE },
    ]) {
      Channel.queue.push({ ...valid, packet: { ...valid.packet, sequence, presentation } });
    }
    Channel.flush();
    expect(a.changed).toHaveBeenCalledTimes(1);
    Channel.queue.push(valid);
    Channel.flush();
    expect(a.people()[0]?.presentation.invert).toBe(true);
  });

  it("requires a fresh reply for a snapshot that arrives just after the expiry deadline", () => {
    const a = connect(), b = connect();
    vi.advanceTimersByTime(100);
    Channel.flush();
    expect(a.people()).toHaveLength(1);
    b.session.setPresentation({ ...initial, frame: 2 });
    const held = Channel.queue.pop();
    if (!held) throw new Error("presentation packet missing");
    const channel = [...Channel.ports].at(-1);
    if (!channel) throw new Error("peer channel missing");
    channel.postMessage = () => {};
    vi.advanceTimersByTime(8100);
    Channel.flush();
    Channel.queue.push(held);
    Channel.flush();
    expect(a.people()).toHaveLength(0);
    expect(a.changed).toHaveBeenLastCalledWith([]);
  });
});
