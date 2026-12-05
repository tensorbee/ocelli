import assert from "node:assert/strict";
import { test } from "node:test";
import { opacitySequence, pages, recordOf, summarize } from "../src/fusion_timing.mjs";

const expected = {
  viewport: 0, generation: 6, back: 25, front: 26, extent: [640, 480],
  opacity: 0.25, uploads: "1",
};

function draw(id = 70, opacity = 0.25) {
  const stamp = { id, serial: "8", viewport: 0, generation: 6, mode: 0, index: 1,
    back: { series: 4, residencyId: 25 }, front: { series: 5, residencyId: 26, opacity } };
  return {
    tier: "B", applied: true, opacity, durationMs: 2, extent: [640, 480],
    request: { ...stamp, kind: "fusion" },
    reply: { ...stamp, kind: "fusionFacts", ok: true, ready: true, rect: [0, 0, 400, 200], sampleUploads: "1" },
  };
}

test("counts only an applied exact matched pair at the observed requested tier", () => {
  assert.equal(recordOf(draw(), "B", expected).valid, true);
  assert.equal(recordOf(draw(), "A", expected).reason, "wrong-tier");
  assert.equal(recordOf({ ...draw(), applied: false }, "B", expected).reason, "unapplied");
  assert.equal(recordOf({ ...draw(), reply: { ...draw().reply, serial: "9" } }, "B", expected).reason, "wrong-draw");
  assert.equal(recordOf({ ...draw(), extent: [650, 480] }, "B", expected).reason, "wrong-extent");
  const resampled = draw();
  resampled.reply.sampleUploads = "2";
  assert.equal(recordOf(resampled, "B", expected).reason, "wrong-opacity-step");
});

test("five fresh qualified first spans give only a tier-specific median", () => {
  const groups = Array.from({ length: pages }, (_, index) =>
    [recordOf({ ...draw(), durationMs: index }, "B", expected)]);
  assert.equal(summarize("B", groups, "first").value, 2);
  groups[3][0] = recordOf(draw(), "A", expected);
  const invalid = summarize("B", groups, "first");
  assert.equal(invalid.value, null);
  assert.equal(invalid.invalid, 1);
  assert.equal(invalid.attempts.length, pages);
});

test("opacity spans are twelve ordered real changes per page", () => {
  const groups = Array.from({ length: pages }, () =>
    opacitySequence.map((opacity, index) => recordOf(draw(70 + index, opacity), "B", { ...expected, opacity })));
  const result = summarize("B", groups, "opacity");
  assert.equal(result.value, 2);
  assert.equal(result.attempts.length, 60);
  groups[2][5] = groups[2][4];
  assert.equal(summarize("B", groups, "opacity").value, null);
});

test("the browser clock witnesses the real page handler after applying its reply", async () => {
  const { runInNewContext } = await import("node:vm");
  const { installFusionClock } = await import("../src/viewer_fusion_work.mjs");
  class NativeWorker {
    postMessage(message) { this.posted = message; }
    set onmessage(handler) { this.handle = handler; }
    get onmessage() { return this.handle; }
  }
  const prior = {};
  const vp = { mprFusion: { serial: "8", presentation: prior, applied: { front: { opacity: 0.5 } } },
    mprCanvas: { width: 640, height: 480 } };
  let now = 4;
  const window = { Worker: NativeWorker };
  runInNewContext(`(${installFusionClock.toString()})()`, {
    window, viewports: [vp], activeViewport: () => vp, performance: { now: () => now },
  });
  const worker = new window.Worker("/volume-worker.js");
  const packet = draw();
  worker.onmessage = ({ data }) => {
    if (data.id !== packet.request.id) return;
    vp.mprFusion.presentation = {};
    vp.mprFusion.applied.front.opacity = 0.25;
    now = 12;
  };
  window.__fusionClock.armed = true;
  worker.postMessage(packet.request);
  worker.onmessage({ data: { ...packet.reply, id: 200 } });
  assert.equal(window.__fusionClock.result, null);
  now = 7;
  worker.onmessage({ data: packet.reply });
  assert.equal(window.__fusionClock.result.durationMs, 8);
  assert.equal(window.__fusionClock.result.applied, true);
  assert.equal(window.__fusionClock.result.opacity, 0.25);
});

test("a matched response discarded by the page stays unqualified", async () => {
  const { runInNewContext } = await import("node:vm");
  const { installFusionClock } = await import("../src/viewer_fusion_work.mjs");
  class NativeWorker {
    postMessage() {}
    set onmessage(handler) { this.handle = handler; }
    get onmessage() { return this.handle; }
  }
  const vp = { mprFusion: { serial: "8", presentation: {}, applied: { front: { opacity: 0.25 } } },
    mprCanvas: { width: 640, height: 480 } };
  const window = { Worker: NativeWorker };
  runInNewContext(`(${installFusionClock.toString()})()`, {
    window, viewports: [vp], activeViewport: () => vp, performance: { now: () => 4 },
  });
  const worker = new window.Worker("/volume-worker.js");
  worker.onmessage = () => {};
  const packet = draw();
  window.__fusionClock.armed = true;
  worker.postMessage(packet.request);
  worker.onmessage({ data: packet.reply });
  assert.equal(window.__fusionClock.result.applied, false);
  assert.equal(recordOf({ ...window.__fusionClock.result, tier: "B" }, "B", expected).reason, "unapplied");
});

test("adapter evidence distinguishes hardware tiers and rejects an unequipped context", async () => {
  const { observedTier } = await import("../src/viewer_fusion_work.mjs");
  assert.equal(observedTier(["[gpucount] device ok ocelli device"]), "unidentified");
  assert.equal(observedTier(["[gpucount] WebGPU hardware apple metal", "[gpucount] device ok ocelli device"]), "A");
  assert.equal(observedTier(["[gpucount] WebGL2 ANGLE Metal"]), "B");
  assert.equal(observedTier(["[gpucount] WebGL2 SwiftShader"]), "unidentified");
});

test("a named prepare refusal remains a refusal without inventing a span", async () => {
  const { runInNewContext } = await import("node:vm");
  const { installFusionClock } = await import("../src/viewer_fusion_work.mjs");
  class NativeWorker {
    postMessage() {}
    set onmessage(handler) { this.handle = handler; }
    get onmessage() { return this.handle; }
  }
  const window = { Worker: NativeWorker };
  runInNewContext(`(${installFusionClock.toString()})()`, { window });
  const worker = new window.Worker("/volume-worker.js");
  worker.onmessage = () => {};
  window.__fusionClock.armed = true;
  worker.postMessage({ kind: "fusion-prepare", id: 71 });
  worker.onmessage({ data: { kind: "status", id: 70, ok: false, name: "other" } });
  assert.equal(window.__fusionClock.result, null);
  worker.onmessage({ data: { kind: "status", id: 71, ok: false, name: "fusion-unavailable" } });
  assert.equal(window.__fusionClock.result.durationMs, undefined);
  assert.equal(recordOf({ ...window.__fusionClock.result, tier: "B" }, "B", expected).reason, "fusion-unavailable");
});

test("issuer rejects an armed or in-flight timing request before sending another", async () => {
  const { runInNewContext } = await import("node:vm");
  const { issue } = await import("../src/viewer_fusion_work.mjs");
  for (const clock of [{ armed: true, pending: null }, { armed: false, pending: {} }]) {
    const window = { __fusionClock: clock };
    const stub = { evaluate: async (callback) => runInNewContext(`(${callback.toString()})()`, { window }) };
    await assert.rejects(issue(stub, () => assert.fail("overlap cannot issue a second draw")),
      /a fusion timing request is already unresolved/u);
  }
});

test("an unqualified acquisition retains its refusals without emitting a scalar", async () => {
  const { qualifiedFusionResult } = await import("../src/viewer_fusion_work.mjs");
  const groups = Array.from({ length: pages }, () => [recordOf(draw(), "B", expected)]);
  const admitted = qualifiedFusionResult(summarize("B", groups, "first"), "123.0", "B");
  assert.equal(admitted.value, 2);
  assert.equal(admitted.instrument.tier, "B");
  groups[1][0] = recordOf(draw(), "A", expected);
  assert.throws(() => qualifiedFusionResult(summarize("B", groups, "first"), "123.0", "B"),
    /F-254 unqualified acquisition .*"reason":"wrong-tier"/u);
});
