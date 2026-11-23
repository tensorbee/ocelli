import { test } from "node:test";
import assert from "node:assert/strict";
import vm from "node:vm";

import {
  attachDecodeProbe,
  DECODE_PROBE_SCRIPT,
  emptyDecodeCounts,
  foldDecode30,
} from "../src/video_playback_decode.mjs";

const counts30 = () => ({
  configured: 1,
  decode_calls: Array.from({ length: 30 }, (_, n) => ({ type: n === 0 ? "key" : "delta", at: n })),
  closed_outputs: 30,
  close_calls: 30,
});

// Every control below executes the module's actual script text in a labelled
// CPU realm. No browser, no worker process and no performance acquisition
// runs here, and no result is a measurement.

/** A CPU realm whose only inputs are the declared globals the probe needs. */
function probeRealm({ withCodecs = true, preinstalled = false } = {}) {
  const traffic = { decodes: 0, closes: 0 };
  class FakeVideoDecoder {
    decode() { traffic.decodes += 1; return "labelled"; }
    configure() { return "labelled"; }
  }
  class FakeVideoFrame {
    get format() { return "I420"; }
    get codedWidth() { return 64; }
    close() { traffic.closes += 1; }
  }
  const self = preinstalled ? { __decodeProbe: { labelled: true } } : {};
  const globals = { self, performance: { now: () => 0 } };
  if (withCodecs) {
    globals.VideoDecoder = FakeVideoDecoder;
    globals.VideoFrame = FakeVideoFrame;
  }
  return { context: vm.createContext(globals), globals, self, traffic };
}

test("the probe script, executed, installs the probe and intercepts real decoder traffic", () => {
  // The former probe source was an un-invoked arrow string, so evaluate
  // answered a function and installed nothing. The repaired script is an
  // invoked expression: the realm below proves the installation ran and that
  // the patched prototypes carry actual calls into it.
  const realm = probeRealm();
  const reply = vm.runInContext(DECODE_PROBE_SCRIPT, realm.context);
  assert.equal(reply, "installed", "the script executes its installation");
  assert.equal(typeof reply, "string", "evaluate must never answer a bare function");
  const probe = vm.runInContext("self.__decodeProbe", realm.context);
  assert.notEqual(probe, undefined, "self.__decodeProbe exists after the script ran");
  vm.runInContext(
    "new VideoDecoder().configure({}); new VideoDecoder().decode({ type: 'key' });" +
    "new VideoFrame().close();",
    realm.context,
  );
  assert.equal(realm.traffic.decodes, 1, "the real decode reached the decoder");
  assert.equal(realm.traffic.closes, 1, "the real close reached the frame");
  const recorded = vm.runInContext(
    "self.__decodeProbe", realm.context,
  );
  assert.equal(recorded.configured, 1);
  assert.equal(recorded.decode_calls.length, 1);
  assert.equal(recorded.decode_calls[0].type, "key");
  assert.equal(recorded.closed_outputs, 1);
  assert.equal(recorded.close_calls, 1);
});

test("the probe script answers absent without WebCodecs and already when installed", () => {
  const bare = probeRealm({ withCodecs: false });
  assert.equal(vm.runInContext(DECODE_PROBE_SCRIPT, bare.context), "absent");
  assert.equal(vm.runInContext("self.__decodeProbe", bare.context), undefined);
  const twice = probeRealm();
  assert.equal(vm.runInContext(DECODE_PROBE_SCRIPT, twice.context), "installed");
  assert.equal(vm.runInContext(DECODE_PROBE_SCRIPT, twice.context), "already");
  const held = probeRealm({ preinstalled: true });
  assert.equal(vm.runInContext(DECODE_PROBE_SCRIPT, held.context), "already");
});

test("exactly 30 inputs, 30 closed outputs and identity 29 is the only observed verdict", () => {
  const observed = foldDecode30({
    counts: counts30(), presentedIdentity: 29, elapsedMs: 12.5,
    freshScope: true, newCommit: true,
  });
  assert.deepEqual(observed, { status: "observed", elapsed_ms: 12.5, inputs: 30, outputs: 30 });
});

test("any count that misses the proof is an unavailable cause, never a figure", () => {
  const short = counts30();
  short.decode_calls.pop();
  assert.deepEqual(
    foldDecode30({
      counts: short, presentedIdentity: 29, elapsedMs: 12.5,
      freshScope: true, newCommit: true,
    }),
    {
      status: "unavailable",
      reason: "the fresh producer decoded 29 inputs and closed 30 output frames, not exactly 30 and 30",
      inputs: 29, outputs: 30,
    },
  );
  const unclosed = counts30();
  unclosed.closed_outputs = 31;
  const wrong = foldDecode30({
    counts: unclosed, presentedIdentity: 29, elapsedMs: 12.5,
    freshScope: true, newCommit: true,
  });
  assert.equal(wrong.status, "unavailable");
  assert.match(wrong.reason, /31 output frames/);
  const wrongFrame = foldDecode30({
    counts: counts30(), presentedIdentity: 12, elapsedMs: 12.5,
    freshScope: true, newCommit: true,
  });
  assert.equal(wrongFrame.status, "unavailable");
  assert.match(wrongFrame.reason, /identity 12, not 29/);
  const unmeasured = foldDecode30({
    counts: counts30(), presentedIdentity: 29, elapsedMs: Number.NaN,
    freshScope: true, newCommit: true,
  });
  assert.equal(unmeasured.status, "unavailable");
  assert.match(unmeasured.reason, /not a finite observation/);
  const uninstrumented = foldDecode30({
    counts: null, presentedIdentity: 29, elapsedMs: 12.5,
    freshScope: true, newCommit: true,
  });
  assert.equal(uninstrumented.status, "unavailable");
  assert.match(uninstrumented.reason, /never instrumented/);
});

test("counts that are not bound to a fresh scope, or a frame that is not a new commit, are refused", () => {
  // Exactly 30 and 30 without the fresh same-scope proof is insufficient:
  // the counts could belong to a previous producer's worker.
  const unbound = foldDecode30({
    counts: counts30(), presentedIdentity: 29, elapsedMs: 12.5,
    freshScope: false, newCommit: true,
  });
  assert.equal(unbound.status, "unavailable");
  assert.match(unbound.reason, /fresh worker scope/);
  assert.equal(unbound.inputs, null);
  // A retained physical frame from the previous producer, however identical,
  // can never satisfy a repetition.
  const retained = foldDecode30({
    counts: counts30(), presentedIdentity: 29, elapsedMs: 12.5,
    freshScope: true, newCommit: false,
  });
  assert.equal(retained.status, "unavailable");
  assert.match(retained.reason, /retained frame/);
});

test("the fresh source must start from a key chunk and configure its decoder once", () => {
  const twice = counts30();
  twice.configured = 2;
  const reconfigured = foldDecode30({
    counts: twice, presentedIdentity: 29, elapsedMs: 12.5,
    freshScope: true, newCommit: true,
  });
  assert.equal(reconfigured.status, "unavailable");
  assert.match(reconfigured.reason, /configured its decoder 2 times, not once/);
  const delta = counts30();
  delta.decode_calls[0] = { type: "delta", at: 0 };
  const midGop = foldDecode30({
    counts: delta, presentedIdentity: 29, elapsedMs: 12.5,
    freshScope: true, newCommit: true,
  });
  assert.equal(midGop.status, "unavailable");
  assert.match(midGop.reason, /not a key chunk at its random access point/);
});

/** A labelled fake worker. Its evaluate answers only the probe script and
 * the counts read; a closed worker refuses like a real one does. */
class FakeWorker {
  constructor(reply, counts) {
    this.reply = reply;
    this.counts = counts;
    this.closed = false;
    this.listeners = {};
  }
  on(event, cb) { (this.listeners[event] ??= []).push(cb); }
  off(event, cb) {
    this.listeners[event] = (this.listeners[event] ?? []).filter((one) => one !== cb);
  }
  emit(event) { for (const cb of [...(this.listeners[event] ?? [])]) cb(); }
  close() { this.closed = true; this.emit("close"); }
  async evaluate(script) {
    if (this.closed) throw new Error("labelled closed worker");
    if (script === DECODE_PROBE_SCRIPT) return this.reply;
    return this.counts === null ? null : {
      configured: this.counts.configured,
      decode_calls: this.counts.decode_calls.slice(),
      closed_outputs: this.counts.closed_outputs,
      close_calls: this.counts.close_calls,
    };
  }
}

/** A labelled fake page whose live worker array reindexes on close, exactly
 * like Playwright's. */
class FakePage {
  constructor() { this.live = []; this.handler = null; }
  on(event, handler) { this.handler = handler; }
  off(event, handler) { if (this.handler === handler) this.handler = null; }
  start(worker) { this.live.push(worker); this.handler?.(worker); }
  closeFirst() { this.live.shift(); }
}

test("a scope keeps its own worker object: a closed first worker never reads the second worker's counts", async () => {
  const page = new FakePage();
  const first = new FakeWorker("installed", counts30());
  const second = new FakeWorker("installed", {
    configured: 1, decode_calls: [{ type: "key", at: 0 }], closed_outputs: 1, close_calls: 1,
  });
  const probe = await attachDecodeProbe(page);
  page.start(first);
  page.start(second);
  await new Promise((done) => setTimeout(done, 0));
  let report = await probe.countsByScope();
  assert.equal(report.scopes.length, 2);
  assert.equal(report.scopes[0].counts.decode_calls.length, 30);
  assert.equal(report.scopes[1].counts.decode_calls.length, 1);
  // The first worker closes: the close event fires and the live array
  // reindexes, the second moves to position 0. The scope must still read its
  // own worker, and report the closed scope honestly instead of the
  // survivor's counters.
  first.close();
  page.closeFirst();
  assert.equal(page.live[0], second);
  report = await probe.countsByScope();
  assert.equal(report.scopes.length, 2, "the closed scope keeps its place");
  assert.equal(report.scopes[0].dead, true, "the closed scope reports itself dead");
  assert.equal(report.scopes[0].counts.decode_calls.length, 30, "its own last counts");
  assert.equal(report.scopes[1].counts.decode_calls.length, 1);
  assert.equal(report.scopes[1].dead, false);
  probe.dispose();
});

test("a scope whose patch never reported installed contributes no counts", async () => {
  const page = new FakePage();
  const refusing = new FakeWorker(() => { throw new Error("labelled refusal"); }, null);
  refusing.evaluate = async () => { throw new Error("labelled refusal"); };
  const installed = new FakeWorker("installed", counts30());
  const probe = await attachDecodeProbe(page);
  page.start(refusing);
  page.start(installed);
  await new Promise((done) => setTimeout(done, 0));
  const report = await probe.countsByScope();
  assert.equal(report.scopes.length, 2);
  assert.equal(report.scopes[0].counts, null, "an uninstrumented worker carries no counts");
  assert.ok(report.failures.length >= 1, "the refused patch is recorded, never swallowed");
  assert.equal(report.scopes[1].counts.decode_calls.length, 30);
  probe.dispose();
});

test("dispose removes the probe's own listeners, so a later worker is never attached", async () => {
  const page = new FakePage();
  const first = new FakeWorker("installed", counts30());
  const probe = await attachDecodeProbe(page);
  page.start(first);
  probe.dispose();
  assert.equal(page.handler, null, "the page listener is gone");
  assert.deepEqual(first.listeners.close ?? [], [], "the worker listener is gone");
  page.start(new FakeWorker("installed", counts30()));
  const report = await probe.countsByScope();
  assert.equal(report.scopes.length, 1, "the later worker was never attached");
});

test("emptyDecodeCounts has the four closed fields the fold reads", () => {
  assert.deepEqual(emptyDecodeCounts(), { configured: 0, decode_calls: [], closed_outputs: 0, close_calls: 0 });
});
