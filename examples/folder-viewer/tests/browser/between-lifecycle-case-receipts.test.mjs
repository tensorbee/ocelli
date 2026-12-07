import assert from "node:assert/strict";
import { test } from "node:test";
import { betweenLifecycleControl, normalizeBetweenLifecycle, verifyBetweenLifecycle } from "./between-lifecycle-case-receipts.mjs";

function state(series, grey, position, extent) {
  const identity = { viewport: 0, generation: series === 2 ? 4 : 5, series, residency: series };
  return { identity, local: true, uid: `2.25.2619.${series}`, visible: true,
    readout: position === null ? null : `${position.toFixed(2)} · ${position * 10} mm`,
    checked: position !== null, position, extent, rgba: [grey, grey, grey, 255],
    fingerprint: `${extent.join("x")}:${grey.toString(16)}`, provider: { kind: "provider", ...identity, tier: "C" } };
}

function sample() {
  return { before: state(2, 191, 0.5, [100, 100]), refused: state(2, 191, 0.5, [100, 100]),
    resized: state(2, 191, 0.5, [80, 80]), windowed: state(2, 146, 0.5, [80, 80]), retried: state(2, 164, 1.5, [80, 80]),
    replacement: state(1, 223, null, [80, 80]), after: state(1, 223, null, [80, 80]),
    execution: { rendererSelection: "explicit-cpu", refusal: "test-injected-wire-index" },
    injection: { id: 15, viewport: 0, generation: 4, series: 2, originalIndex: 1.5, sentIndex: -0.5 },
    refusal: { kind: "status", id: 15, ok: false, name: "plane-out-of-range" },
    retryWire: { id: 17, kind: "facts", ok: true, viewport: 0, generation: 4, residency: 2, index: 1.5 },
    retryGeometry: { spatialIndex: 1.5, origin: [11, 13, 15], slicePositionMm: 15 },
    window: { centre: 101.5, width: 29 }, oldFacts: { viewport: 0, generation: 4, residency: 2, index: 0.5 } };
}

test("requires the same owner through refusal, resize, W/L and successful retry", () => {
  verifyBetweenLifecycle(sample());
  for (const edit of [
    w => { w.before.local = false; },
    w => { w.resized = w.before; },
    w => { w.windowed.identity.generation += 1; },
    w => { w.retried.provider = null; },
    w => { w.retried.rgba = w.windowed.rgba; },
    w => { w.refused.fingerprint = "100x100:aa"; },
    w => { w.refusal.ok = true; },
    w => { w.refusal.id += 1; },
    w => { w.injection.sentIndex = 1.5; },
    w => { w.injection.series = 1; },
    w => { w.execution.refusal = "ordinary"; },
    w => { w.retryWire.id = w.refusal.id; },
    w => { w.retryWire.ok = false; },
    w => { w.retryWire.residency = 1; },
  ]) {
    const witness = sample();
    edit(witness);
    assert.throws(() => verifyBetweenLifecycle(witness));
  }
});

test("requires the old held response and identical visible new source publication after delivery", () => {
  for (const edit of [
    w => { w.oldFacts.generation = 5; },
    w => { w.oldFacts.residency = 1; },
    w => { w.replacement.uid = "2.25.2619.2"; },
    w => { w.after.checked = true; },
    w => { w.after.fingerprint = "80x80:99"; },
  ]) {
    const witness = sample();
    edit(witness);
    assert.throws(() => verifyBetweenLifecycle(witness));
  }
});

test("accepts only one pinned direct observation, scoped without promoting a tier", () => {
  const before = { runId: "1".repeat(32), tree: "2".repeat(40), script: "examples/folder-viewer/tests/browser/mpr.mjs",
    invocation: "mpr/default",
    ...Object.fromEntries(["artifactDigest", "acquisitionDigest", "binarySha256", "servedAssetsSha256", "scriptSha256"]
      .map(key => [key, "3".repeat(64)])) };
  const event = { ...before, name: "folder-between-slices-position-lifecycle", witness: sample(),
    control: { selector: betweenLifecycleControl, visible: true, enabled: true } };
  const line = e => "F262_BETWEEN_LIFECYCLE " + JSON.stringify(e);
  const context = { before, after: before, status: 0, signal: null };
  const result = normalizeBetweenLifecycle(line(event), context);
  assert.deepEqual(result.viewerEvidence, []);
  assert.equal(result.scopedObservations[0].forced, true);
  assert.equal(result.scopedObservations[0].tier, undefined);
  assert.equal(result.scopedObservations[0].provider, undefined);
  assert.equal(result.scopedObservations[0].providerScope, "folder-mpr-lifecycle");
  assert.equal(result.scopedObservations[0].outcome, "observed");
  assert.deepEqual(result.scopedObservations[0].routeWitness.execution,
    { rendererSelection: "explicit-cpu", refusal: "test-injected-wire-index" });
  assert.throws(() => normalizeBetweenLifecycle(line(event), { ...context, status: 1 }));
  assert.throws(() => normalizeBetweenLifecycle(line(event), { ...context, before: { ...before, pilot: true }, after: { ...before, pilot: true } }));
  assert.throws(() => normalizeBetweenLifecycle(line(event), { ...context, after: { ...before, tree: "0".repeat(40) } }));
  assert.throws(() => normalizeBetweenLifecycle(line({ ...event, runId: "4".repeat(32) }), context));
  assert.throws(() => normalizeBetweenLifecycle(line({ ...event, control: { ...event.control, visible: false } }), context));
  assert.throws(() => normalizeBetweenLifecycle([line(event), line(event)].join("\n"), context));
});
