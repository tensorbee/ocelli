import assert from "node:assert/strict";
import { test } from "node:test";

import { normalizeOneToOne, oneToOnePixelDigest } from "./one-to-one-case-receipts.mjs";
import { receiptPrefix } from "./workflow-case-receipts.mjs";

const before = {
  tree: "1".repeat(40), runId: "2".repeat(32), scriptSha256: "3".repeat(64),
  artifactDigest: "4".repeat(64), binarySha256: "5".repeat(64), servedAssetsSha256: "6".repeat(64),
  invocation: "one-to-one/default", script: "examples/folder-viewer/tests/browser/one-to-one.mjs",
};
const direct = { before, after: globalThis.structuredClone(before), status: 0, signal: null };
const packet = {
  runId: before.runId, invocation: before.invocation, name: "local-stack-one-to-one-square-pixels",
  binarySha256: before.binarySha256, servedAssetsSha256: before.servedAssetsSha256,
  control: { selector: "#one-to-one", visible: true, enabled: true },
  witness: {
    provider: "native-canvas-2d", identity: ["f204-p.dcm", "2.25.21340", "2.25.21341", 0],
    modes: ["fit", "one"], revisions: [1, 2], dpr: 2, extent: [128, 96], pixelCount: 12288,
    pixelSha256: "9609e44f14a1a10f10e7a527fb850d526c606247058afc37184ec27ee147088e",
  },
};
const output = entry => receiptPrefix + JSON.stringify(entry) + "\n";

test("one-to-one records the actual native route without a tier qualification", () => {
  const result = normalizeOneToOne(output(packet), direct);
  assert.deepEqual(result.scopedObservations, []);
  const [entry] = result.viewerEvidence;
  assert.equal(entry.workflow, "stack-one-to-one");
  assert.equal(entry.source, "local");
  assert.equal(entry.providerScope, "stack-ui-canvas");
  assert.equal(entry.routeWitness.provider, "native-canvas-2d");
  assert.equal(entry.outcome, "observed");
  assert.ok(!Object.hasOwn(entry, "provider"));
  assert.equal(entry.artifactDigest, before.artifactDigest);
  assert.ok(!Object.hasOwn(entry, "tier"));
});

test("one-to-one rejects guessed tier, other action, and different paint", () => {
  for (const [alter, error] of [
    [entry => { entry.control.visible = false; }, /real one-to-one toolbar action/],
    [entry => { entry.control.selector = "#fit"; }, /real one-to-one toolbar action/],
    [entry => { entry.witness.provider = "webgpu"; }, /native stack Canvas2D/],
    [entry => { entry.witness.identity[2] = "2.25.21342"; }, /wrong painted local fixture/],
    [entry => { entry.witness.revisions = [2, 2]; }, /did not publish a new raster/],
    [entry => { entry.witness.extent[1] = 95; }, /wrong physical.*extent/],
    [entry => { entry.witness.pixelSha256 = oneToOnePixelDigest([0, 1]); }, /differs from the stored fixture/],
    [entry => { entry.witness.tier = "C"; }, /cannot assign a tier/],
    [entry => { entry.tier = "C"; }, /cannot assign a tier/],
  ]) {
    const entry = globalThis.structuredClone(packet);
    alter(entry);
    assert.throws(() => normalizeOneToOne(output(entry), direct), error);
  }
});

test("one-to-one rejects missing packets, duplicate packets, drift and failed processes", () => {
  assert.throws(() => normalizeOneToOne("suite passed\n", direct), /expected one registered/);
  assert.throws(() => normalizeOneToOne(output(packet).repeat(2), direct), /expected one registered/);
  assert.throws(() => normalizeOneToOne(output({ ...packet, runId: "f".repeat(32) }), direct), /another binding/);
  assert.throws(() => normalizeOneToOne(output(packet), {
    ...direct, after: { ...before, binarySha256: "f".repeat(64) },
  }), /source or artifact binding changed/);
  assert.throws(() => normalizeOneToOne(output(packet), { ...direct, signal: "SIGTERM" }), /interrupted/);
  assert.throws(() => normalizeOneToOne(output(packet), { ...direct, status: 1 }), /did not pass directly/);
});
