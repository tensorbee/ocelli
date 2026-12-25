import { afterEach, expect, it, vi } from "vitest";
import { connectDisplaySession, type DisplayPresentation } from "./display-session.js";

class Port {
  static latest: Port;
  onmessage: ((event: { data: unknown }) => void) | undefined;
  readonly sent: unknown[] = [];
  closed = false;

  constructor(readonly name: string) {
    Port.latest = this;
  }

  postMessage(data: unknown): void {
    this.sent.push(data);
  }

  close(): void {
    this.closed = true;
  }

  receive(data: unknown): void {
    this.onmessage?.({ data });
  }
}

const base: DisplayPresentation = {
  file: 0, frame: 0, series: { file: 0, frame: 0 }, center: 40, width: 400, fn: "LINEAR", invert: false,
};

const state = (record: string) => ({ version: 2, kind: "state", state: record });

afterEach(() => vi.unstubAllGlobals());

it("routes bounded peer state through the reducer and does not republish a peer paint", () => {
  vi.stubGlobal("BroadcastChannel", Port);
  const applied = { ...base, invert: true };
  const local = { ...applied, frame: 1 };
  const admission = { selection: { file: 0, frame: 0 }, series: base.series,
    window_series: base.series, invert_series: base.series };
  const replica = {
    admission: vi.fn().mockReturnValue(JSON.stringify(admission)),
    state: vi.fn().mockReturnValue("seed"),
    presentation: vi.fn().mockReturnValue(JSON.stringify(base)),
    merge: vi.fn().mockReturnValue(false),
    publish: vi.fn().mockReturnValue(true),
    free: vi.fn(),
  };
  const apply = vi.fn();
  const session = connectDisplaySession(() => replica, {
    room: "test-room", state: "seed", presentation: base,
  }, (source) => source.selection.file === 0, apply);
  if (!session) throw new Error("expected linked room");
  const port = Port.latest;
  expect(port.name).toBe("ocelli.display.test-room");
  expect(port.sent).toEqual([{ version: 2, kind: "join" }]);
  port.receive({ version: 1, kind: "state", state: "legacy" });
  port.receive(state("x".repeat(4097)));
  expect(replica.merge).not.toHaveBeenCalled();

  replica.admission.mockReturnValueOnce(JSON.stringify({ ...admission, selection: { file: 99, frame: 0 } }));
  port.receive(state("wrong-source"));
  expect(replica.merge).not.toHaveBeenCalled();
  port.receive(state("invalid"));
  expect(apply).not.toHaveBeenCalled();
  replica.merge.mockReturnValueOnce(true);
  replica.presentation.mockReturnValue(JSON.stringify(applied));
  port.receive(state("valid"));
  expect(apply).toHaveBeenCalledExactlyOnceWith(applied);
  expect(session.current()).toEqual(applied);
  session.publish(base);
  session.publish(applied, true);
  expect(replica.publish).not.toHaveBeenCalled();
  expect(port.sent).toHaveLength(1);

  replica.state.mockReturnValue("local-record");
  replica.presentation.mockReturnValue(JSON.stringify(local));
  session.publish(local);
  expect(replica.publish).toHaveBeenCalledExactlyOnceWith(JSON.stringify(applied), JSON.stringify(local));
  expect(port.sent.at(-1)).toEqual(state("local-record"));
  expect(session.ticket()).toEqual({ room: "test-room", state: "local-record", presentation: local });
  session.close();
  session.close();
  port.receive(state("late"));
  expect(replica.merge).toHaveBeenCalledTimes(2);
  expect(replica.free).toHaveBeenCalledTimes(1);
  expect(session.ticket()).toBe(false);
  expect(port.closed).toBe(true);
});
