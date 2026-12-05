import { test } from "node:test";
import assert from "node:assert/strict";
import vm from "node:vm";

import {
  attachDecodeProbe,
  DECODE_PROBE_SCRIPT,
  foldDecode30,
} from "../src/video_playback_decode.mjs";

import { coldSeekCounts } from "./helpers/decode_counts.mjs";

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
    get timestamp() { return 5; }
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
    "new VideoDecoder().configure({}); new VideoDecoder().decode({ type: 'key', timestamp: 7 });" +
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
  assert.equal(recorded.decode_calls[0].timestamp, 7);
  assert.deepEqual(Array.from(recorded.output_timestamps), [5]);
  assert.equal(recorded.closed_outputs, 1);
  assert.equal(recorded.close_calls, 1);
});

test("a second close reaches the frame and does not add another output identity", () => {
  const realm = probeRealm();
  assert.equal(vm.runInContext(DECODE_PROBE_SCRIPT, realm.context), "installed");
  vm.runInContext("const frame = new VideoFrame(); frame.close(); frame.close();", realm.context);
  assert.equal(realm.traffic.closes, 2);
  const counts = vm.runInContext("self.__decodeProbe", realm.context);
  assert.equal(counts.closed_outputs, 1);
  assert.deepEqual(Array.from(counts.output_timestamps), [5]);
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

test("the production cold seek proves the group, reorder drain and target frame", () => {
  const observed = foldDecode30({
    counts: coldSeekCounts(), presentedIdentity: 29, elapsedMs: 12.5,
    freshScope: true, newCommit: true,
  });
  assert.deepEqual(observed, { status: "observed", elapsed_ms: 12.5, inputs: 31, outputs: 30 });
});

test("any count that misses the proof is an unavailable cause, never a figure", () => {
  const short = coldSeekCounts();
  short.decode_calls.pop();
  assert.deepEqual(
    foldDecode30({
      counts: short, presentedIdentity: 29, elapsedMs: 12.5,
      freshScope: true, newCommit: true,
    }),
    {
      status: "unavailable",
      reason: "the fresh producer decoded 30 inputs and closed 30 output frames, expected 31 and 30",
      inputs: 30, outputs: 30,
    },
  );
  const unclosed = coldSeekCounts();
  unclosed.closed_outputs = 31;
  const wrong = foldDecode30({
    counts: unclosed, presentedIdentity: 29, elapsedMs: 12.5,
    freshScope: true, newCommit: true,
  });
  assert.equal(wrong.status, "unavailable");
  assert.match(wrong.reason, /31 output frames/);
  const wrongFrame = foldDecode30({
    counts: coldSeekCounts(), presentedIdentity: 12, elapsedMs: 12.5,
    freshScope: true, newCommit: true,
  });
  assert.equal(wrongFrame.status, "unavailable");
  assert.match(wrongFrame.reason, /identity 12, not 29/);
  const unmeasured = foldDecode30({
    counts: coldSeekCounts(), presentedIdentity: 29, elapsedMs: Number.NaN,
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

test("counts without a fresh scope or a new commit are refused", () => {
  // Correct counts without the fresh same-scope proof are insufficient:
  // the counts could belong to a previous producer's worker.
  const unbound = foldDecode30({
    counts: coldSeekCounts(), presentedIdentity: 29, elapsedMs: 12.5,
    freshScope: false, newCommit: true,
  });
  assert.equal(unbound.status, "unavailable");
  assert.match(unbound.reason, /fresh worker scope/);
  assert.equal(unbound.inputs, null);
  // A retained physical frame from the previous producer, however identical,
  // can never satisfy a repetition.
  const retained = foldDecode30({
    counts: coldSeekCounts(), presentedIdentity: 29, elapsedMs: 12.5,
    freshScope: true, newCommit: false,
  });
  assert.equal(retained.status, "unavailable");
  assert.match(retained.reason, /retained frame/);
});

test("the cold seek requires the initial configure and reset configure", () => {
  const twice = coldSeekCounts();
  twice.configured = 1;
  const reconfigured = foldDecode30({
    counts: twice, presentedIdentity: 29, elapsedMs: 12.5,
    freshScope: true, newCommit: true,
  });
  assert.equal(reconfigured.status, "unavailable");
  assert.match(reconfigured.reason, /expected two decoder configurations/);
  const delta = coldSeekCounts();
  delta.decode_calls[0] = { type: "delta", at: 0 };
  const midGop = foldDecode30({
    counts: delta, presentedIdentity: 29, elapsedMs: 12.5,
    freshScope: true, newCommit: true,
  });
  assert.equal(midGop.status, "unavailable");
  assert.match(midGop.reason, /first input must be the group key frame/);
});

test("a wrong next key frame cannot prove the reorder drain", () => {
  const counts = coldSeekCounts();
  counts.decode_calls[30].timestamp = 60_000_000;
  const row = foldDecode30({
    counts, presentedIdentity: 29, elapsedMs: 12.5, freshScope: true, newCommit: true,
  });
  assert.equal(row.status, "unavailable");
  assert.match(row.reason, /next key frame at identity 30/);
});

test("duplicate input and output identities cannot prove the complete group", () => {
  for (const useInput of [true, false]) {
    const counts = coldSeekCounts();
    if (useInput) {
      counts.decode_calls[29].timestamp = counts.decode_calls[28].timestamp;
    } else {
      counts.output_timestamps[29] = counts.output_timestamps[28];
    }
    const row = foldDecode30({
      counts, presentedIdentity: 29, elapsedMs: 12.5, freshScope: true, newCommit: true,
    });
    assert.equal(row.status, "unavailable");
    assert.match(row.reason, /complete group identities/);
  }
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
      output_timestamps: this.counts.output_timestamps?.slice() ?? [],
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
  const first = new FakeWorker("installed", coldSeekCounts());
  const second = new FakeWorker("installed", {
    configured: 1, decode_calls: [{ type: "key", at: 0 }], closed_outputs: 1, close_calls: 1,
  });
  const probe = await attachDecodeProbe(page);
  page.start(first);
  page.start(second);
  await new Promise((done) => setTimeout(done, 0));
  let report = await probe.countsByScope();
  assert.equal(report.scopes.length, 2);
  assert.equal(report.scopes[0].counts.decode_calls.length, 31);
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
  assert.equal(report.scopes[0].counts.decode_calls.length, 31, "its own last counts");
  assert.equal(report.scopes[1].counts.decode_calls.length, 1);
  assert.equal(report.scopes[1].dead, false);
  probe.dispose();
});

test("a scope whose patch never reported installed contributes no counts", async () => {
  const page = new FakePage();
  const refusing = new FakeWorker(() => { throw new Error("labelled refusal"); }, null);
  refusing.evaluate = async () => { throw new Error("labelled refusal"); };
  const installed = new FakeWorker("installed", coldSeekCounts());
  const probe = await attachDecodeProbe(page);
  page.start(refusing);
  page.start(installed);
  await new Promise((done) => setTimeout(done, 0));
  const report = await probe.countsByScope();
  assert.equal(report.scopes.length, 2);
  assert.equal(report.scopes[0].counts, null, "an uninstrumented worker carries no counts");
  assert.ok(report.failures.length >= 1, "the refused patch is recorded, never swallowed");
  assert.equal(report.scopes[1].counts.decode_calls.length, 31);
  probe.dispose();
});

test("dispose removes the probe's own listeners, so a later worker is never attached", async () => {
  const page = new FakePage();
  const first = new FakeWorker("installed", coldSeekCounts());
  const probe = await attachDecodeProbe(page);
  page.start(first);
  probe.dispose();
  assert.equal(page.handler, null, "the page listener is gone");
  assert.deepEqual(first.listeners.close ?? [], [], "the worker listener is gone");
  page.start(new FakeWorker("installed", coldSeekCounts()));
  const report = await probe.countsByScope();
  assert.equal(report.scopes.length, 1, "the later worker was never attached");
});
