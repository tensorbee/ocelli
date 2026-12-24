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
  file: 0, frame: 0, center: 40, width: 400, fn: "LINEAR", invert: false,
};
const earlierActor = "00000000-0000-4000-8000-000000000001";
const laterActor = "ffffffff-ffff-4fff-8fff-ffffffffffff";

afterEach(() => vi.unstubAllGlobals());

it("applies the greatest valid revision, breaks simultaneous ties, and suppresses an equal paint", () => {
  vi.stubGlobal("BroadcastChannel", Port);
  const apply = vi.fn();
  const founder = connectDisplaySession(base, vi.fn());
  const child = connectDisplaySession(founder.ticket(), apply);
  const port = Port.latest;
  expect(port.name).toBe("ocelli.display." + founder.ticket().room);
  expect(port.sent).toEqual([{ version: 1, kind: "join" }]);
  const next = { ...base, frame: 1 };
  const newest = { ...base, frame: 2 };
  function update(clock: number, actor: string, presentation: unknown) {
    port.receive({ version: 1, kind: "state", revision: { clock, actor, presentation } });
  }
  update(2, earlierActor, next);
  update(2, laterActor, newest);
  update(2, earlierActor, base);
  update(1, laterActor, base);
  update(3, laterActor, { ...base, width: 0 });
  update(3, laterActor, { ...base, width: Number.MIN_VALUE, fn: "LINEAR_EXACT" });
  update(2, laterActor, base);
  expect(apply.mock.calls).toEqual([[next], [newest]]);
  // A layout repaint can repeat the previous local image while an incoming
  // draw is still pending. It has no new intent to publish.
  child.publish(base);
  expect(child.ticket().revision.presentation).toEqual(newest);
  expect(port.sent).toHaveLength(1);
  child.publish(newest);
  expect(port.sent).toHaveLength(1);
  child.publish(next);
  expect(child.ticket().revision.clock).toBe(3);
  expect(port.sent).toHaveLength(2);
  child.close();
  update(4, laterActor, base);
  expect(apply.mock.calls).toEqual([[next], [newest]]);
  expect(port.closed).toBe(true);
  founder.close();
});
