/* global structuredClone */
import assert from "node:assert/strict";
import test from "node:test";
import { normalizeRemoteSlab, remoteSlabInvocation, verifyRemoteSlab } from "./remote-slab-case-receipts.mjs";
import { receiptPrefix } from "./workflow-case-receipts.mjs";

const identity = ["2.25.2031200", "2.25.2031201", "2.25.2031201.7"];
const ownership = [0, 2, 3];
const owner = { viewport: 0, generation: 2, series: 3, residency: 4 };
const instanceGets = Array.from({ length: 12 }, (_, i) => identity[1] + "." + (i + 1)).sort();
export const remoteSlabWitness = {
  identity, acquired: { ownership, frame: 0 }, returned: { ownership, frame: 0 },
  owner, provider: { owner, tier: "A" }, devices: ["device ok fixture"],
  instanceGets, afterGets: instanceGets,
  staged: instanceGets.map((uid, index) => ({ id: 20 + index, index, series: owner.series,
    identity: [identity[0], identity[1], uid], ack: { id: 20 + index, index, series: owner.series, ok: true } })),
  frames: [51, 224, 32, 102].map((byte, blend) => ({
    owner, requestId: blend + 1, sampleCount: 3, stepMm: 5, maxThicknessMm: 50,
    remote: { identity, ownership, ready: true, sourceMatches: true, selectedStagedIndex: 9 },
    publication: { local: false, visible: true, mode: "axial", index: 6, thickness: 10,
      slab: true, blend, gpu: 1, replyId: blend + 1 },
    event: { viewport: 0, residency: 4, mode: 1, index: 6, slabThickness: 10 },
    bytes: Array(3).fill(byte),
  })),
};

test("every exact remote slab pixel must belong to the selected held DICOMweb owner", () => {
  verifyRemoteSlab(remoteSlabWitness);
  for (const change of [
    value => { value.frames[0].publication.local = true; },
    value => { value.frames[1].remote.selectedStagedIndex = 6; },
    value => { value.frames[2].remote.sourceMatches = false; },
    value => { value.staged[9].identity[2] = "2.25.2031201.6"; },
    value => { value.staged[9].ack.index = 6; },
    value => { value.frames[0].publication.index = 9; },
    value => { value.frames[3].event.residency = 3; },
    value => { value.frames[0].bytes[1] = 32; },
    value => { value.frames.pop(); },
    value => { value.returned.frame = 1; },
    value => { value.afterGets = []; },
    value => { value.provider.tier = "B"; },
    value => { value.devices = ["adapter 1 resolved"]; },
  ]) {
    const changed = structuredClone(remoteSlabWitness);
    change(changed);
    assert.throws(() => verifyRemoteSlab(changed));
  }
});

test("a passing unregistered selector remains supplemental", () => {
  const sha = "a".repeat(64);
  const before = { invocation: remoteSlabInvocation, script: "examples/folder-viewer/tests/browser/slab.mjs",
    tree: "8".repeat(40), runId: "9".repeat(32), artifactDigest: sha, acquisitionDigest: sha,
    scriptSha256: sha, binarySha256: sha, servedAssetsSha256: sha };
  const packet = { ...before, name: "dicomweb-axial-four-blends", witness: remoteSlabWitness,
    action: { selector: ".mpr-thickness", visible: true, enabled: true } };
  const stdout = receiptPrefix + JSON.stringify(packet);
  const result = normalizeRemoteSlab(stdout, { before, after: before, status: 0, signal: null });
  assert.deepEqual(result.viewerEvidence, []);
  assert.equal(result.scopedObservations[0].outcome, "supplemental-physical-observed");
  assert.throws(() => normalizeRemoteSlab(stdout, { before, after: before, status: 1, signal: null }));
  const sealedRegistration = { tree: before.tree, artifactDigest: before.artifactDigest, harnessTree: before.tree,
    invocation: before.invocation, script: before.script, args: ["--remote-four-blends"],
    scriptSha256: before.scriptSha256, status: "completed", direct: { status: 0, signal: null } };
  const typed = normalizeRemoteSlab(stdout, { before, after: before, status: 0, signal: null, sealedRegistration });
  assert.equal(typed.viewerEvidence[0].outcome, "observed");
  assert.deepEqual(typed.scopedObservations, []);
  for (const invalid of [{ ...sealedRegistration, args: [] },
    { ...sealedRegistration, harnessTree: "0".repeat(40) },
    { ...sealedRegistration, direct: { status: 1, signal: null } }]) {
    assert.throws(() => normalizeRemoteSlab(stdout, { before, after: before, status: 0, signal: null,
      sealedRegistration: invalid }), /missing exact completed standing/);
  }
});
