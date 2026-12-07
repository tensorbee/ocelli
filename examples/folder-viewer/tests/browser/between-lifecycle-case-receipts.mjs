import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { observeServedAssets } from "./workflow-case-receipts.mjs";

export const betweenLifecycleControl = "[data-between-slices-position]";
export const betweenLifecyclePrefix = "F262_BETWEEN_LIFECYCLE ";
const invocation = "mpr/default";
const script = "examples/folder-viewer/tests/browser/mpr.mjs";
const workflow = "acquired-between-lifecycle";
const name = "folder-between-slices-position-lifecycle";

const visiblePosition = { selector: betweenLifecycleControl, visible: true, enabled: true };
const digest = /^[0-9a-f]{64}$/u;
const nonce = /^[0-9a-f]{32}$/u;

function verifyState(state, series, grey, position) {
  assert.equal(state.local, true);
  assert.equal(state.visible, true);
  assert.equal(state.uid, `2.25.2619.${series}`);
  assert.equal(state.identity.viewport, 0);
  for (const key of ["series", "generation", "residency"]) {
    assert(Number.isSafeInteger(state.identity[key]) && state.identity[key] > 0);
  }
  assert.deepEqual(state.provider, { kind: "provider", ...state.identity, tier: "C" });
  assert.deepEqual(state.rgba, [grey, grey, grey, 255]);
  assert.equal(state.extent.length, 2);
  assert(state.extent.every(value => Number.isSafeInteger(value) && value > 0));
  assert.match(state.fingerprint, /^[1-9]\d*x[1-9]\d*:[0-9a-f]{1,8}$/u);
  assert(state.fingerprint.startsWith(`${state.extent.join("x")}:`));
  assert.equal(state.checked, position !== null);
  assert.equal(state.position, position);
  if (position === null) assert.equal(state.readout, null);
  else assert(state.readout.startsWith(`${position.toFixed(2)} ·`));
}

export function verifyBetweenLifecycle(witness) {
  const { before, refused, resized, windowed, retried, replacement, after, oldFacts } = witness;
  assert.deepEqual(witness.execution, { rendererSelection: "explicit-cpu", refusal: "test-injected-wire-index" });
  const { injection, refusal, retryWire } = witness;
  assert(Number.isSafeInteger(injection?.id) && injection.id > 0, "missing exact injected request");
  assert.deepEqual(injection, { id: injection.id, viewport: 0, generation: before.identity.generation,
    series: before.identity.series, originalIndex: 1.5, sentIndex: -0.5 }, "refusal injection does not belong to the held source");
  assert.deepEqual(refusal, { kind: "status", id: injection.id, ok: false, name: "plane-out-of-range" },
    "the refusal did not answer the injected request");
  assert(Number.isSafeInteger(retryWire?.id) && retryWire.id > injection.id, "missing later successful retry");
  assert.deepEqual(retryWire, { id: retryWire.id, kind: "facts", ok: true, viewport: 0,
    generation: before.identity.generation, residency: before.identity.residency, index: 1.5 },
  "recovery did not publish an unmodified request on the held owner");
  assert.deepEqual(witness.window, { centre: 101.5, width: 29 });
  assert.deepEqual(witness.retryGeometry, { spatialIndex: 1.5, origin: [11, 13, 15], slicePositionMm: 15 });
  for (const [state, grey, position] of [
    [before, 191, 0.5], [refused, 191, 0.5], [resized, 191, 0.5], [windowed, 146, 0.5], [retried, 164, 1.5],
  ]) {
    verifyState(state, 2, grey, position);
    assert.deepEqual(state.identity, before.identity);
  }
  assert.deepEqual(refused, before);
  assert.notDeepEqual(resized.extent, before.extent);
  assert.equal(resized.readout, before.readout);
  assert.equal(windowed.readout, before.readout);
  assert.notEqual(windowed.fingerprint, resized.fingerprint);
  assert.notEqual(retried.fingerprint, windowed.fingerprint);
  verifyState(replacement, 1, 223, null);
  verifyState(after, 1, 223, null);
  assert.notEqual(replacement.identity.generation, before.identity.generation);
  assert.notEqual(replacement.identity.series, before.identity.series);
  assert.deepEqual(oldFacts, { viewport: 0, generation: before.identity.generation, residency: before.identity.residency, index: 0.5 });
  assert.deepEqual(after, replacement);
}

export async function emitBetweenLifecycle({ runId, binary, url, assets }, control, witness) {
  assert.match(runId, nonce);
  assert.deepEqual(control, visiblePosition);
  verifyBetweenLifecycle(witness);
  const servedAssetsSha256 = await observeServedAssets(url, assets);
  const binarySha256 = createHash("sha256").update(await readFile(binary)).digest("hex");
  console.log(betweenLifecyclePrefix + JSON.stringify({ runId, binarySha256, servedAssetsSha256, invocation, name, control, witness }));
}

export function normalizeBetweenLifecycle(stdout, { before, after, status, signal }) {
  assert.equal(status, 0);
  assert.equal(signal, null);
  assert.deepEqual(after, before);
  assert.equal(before.invocation, invocation);
  assert.equal(before.pilot ?? false, false, "lifecycle needs the complete registered MPR invocation");
  assert.equal(before.script, script);
  assert.match(before.tree, /^[a-f0-9]{40}$/u);
  assert.match(before.runId, nonce);
  for (const key of ["artifactDigest", "acquisitionDigest", "binarySha256", "servedAssetsSha256", "scriptSha256"]) {
    assert.match(before[key], digest);
  }
  const records = stdout.split(/\r?\n/u).filter(line => line.startsWith(betweenLifecyclePrefix));
  assert.equal(records.length, 1);
  const event = JSON.parse(records[0].slice(betweenLifecyclePrefix.length));
  for (const key of ["runId", "invocation", "binarySha256", "servedAssetsSha256"]) {
    assert.equal(event[key], before[key]);
  }
  assert.equal(event.name, name);
  assert.deepEqual(event.control, visiblePosition);
  verifyBetweenLifecycle(event.witness);
  return {
    binding: before,
    viewerEvidence: [],
    scopedObservations: [{
      workflow, invocation, case: name, source: "local", control: betweenLifecycleControl,
      tree: before.tree, artifactDigest: before.artifactDigest, exit: status,
      visible: true, enabled: true, settled: true, forced: true, outcome: "observed",
      providerScope: "folder-mpr-lifecycle",
      reason: "Folder raster lifecycle measured with explicit CPU selection and one managed plane refusal.",
      routeWitness: event.witness,
    }],
  };
}
