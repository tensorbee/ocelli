/* global structuredClone */
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { test } from "node:test";
import { normalizeRemoteWorkerRelease, remoteWorkerReleaseCase } from "./remote-worker-release-case-receipts.mjs";
import { receiptPrefix } from "./workflow-case-receipts.mjs";

const { invocation, script, case: name } = remoteWorkerReleaseCase;
const before = { invocation, script, pilot: false, tree: "a".repeat(40), runId: "b".repeat(32),
  artifactDigest: "c".repeat(64), acquisitionDigest: "d".repeat(64), scriptSha256: "e".repeat(64),
  binarySha256: "f".repeat(64), servedAssetsSha256: "1".repeat(64) };
const attempt = { before, after: structuredClone(before), status: 0, signal: null };
const markers = [
  "AC34: the wrapper's box is non-zero after a fault, over the fault state",
  "AC6: the handback is byte-identical, the key image survives, cache.released is the render session's counted release, and the remote surface is gone",
  "S1: a refused release does not count",
];
const requests = [{ side: "decode", id: 22, generation: 5 }, { side: "render", id: 24, generation: 7 }];
const responses = requests.map(request => ({ ...request, kind: "status", ok: true, staged: false, poisoned: false,
  publication: false, ...(request.side === "decode" ? { released: true } : { bound: true }) })).reverse();
const packet = { invocation, name, runId: before.runId, binarySha256: before.binarySha256,
  servedAssetsSha256: before.servedAssetsSha256, fullSummarySha256: createHash("sha256").update(markers.join("\n")).digest("hex"),
  witness: {
    control: { selector: "#remote-local", visible: true, enabled: true },
    owner: { identity: ["2.25.203001", "2.25.203002", "2.25.203003"], cell: 0, kind: 0, frame: 0, spawn: 0,
      decode: 5, render: 7, revision: 8, width: 668, height: 575 },
    physical: [0, 64, 128, 255], counters: { adapterRequests: 0, webglContextAttempts: 0 }, requests, responses,
    releaseCount: { before: 4, after: 5 },
    after: { absent: true, disconnected: true, cancelled: true, idlePair: true, drained: true },
  },
};
const run = (record = packet, state = attempt, sections = markers) => normalizeRemoteWorkerRelease(
  [...sections, receiptPrefix + JSON.stringify(record)].join("\n"), state);

test("matched decode and render retire the live CPU owner through the real standing Show local witness", () => {
  const result = run();
  assert.deepEqual(result.scopedObservations, []);
  assert.equal(result.viewerEvidence.length, 1);
  const evidence = result.viewerEvidence[0];
  assert.deepEqual([evidence.workflow, evidence.invocation, evidence.case, evidence.control, evidence.source,
    evidence.tier, evidence.provider, evidence.forced, evidence.acquisitionScope],
  ["remote-worker-release", "worker/default", name, "#remote-local", "dicomweb", "C", "cpu", false, "full-standing"]);
  assert.deepEqual(evidence.routeWitness, packet.witness);
});

test("release refuses render-only, stale and unrelated acknowledgements, extra or absent cache releases and a retained owner", () => {
  for (const [change, reason] of [
    [w => { w.control.visible = false; }, /missing visible DICOMweb Show local/u],
    [w => { w.physical = [0, 0, 0, 0]; }, /did not publish/u],
    [w => { w.counters.adapterRequests = 1; }, /deep-equal/u],
    [w => { w.requests.pop(); }, /one release on each/u],
    [w => { w.requests[1].generation -= 1; }, /did not own the observed generation/u],
    [w => { w.responses.pop(); }, /two matched worker acknowledgements/u],
    [w => { w.responses[1].id += 2; }, /did not retire the exact worker source/u],
    [w => { w.responses[1].released = false; }, /did not retire the exact worker source/u],
    [w => { w.responses[0].publication = true; }, /did not retire the exact worker source/u],
    [w => { w.releaseCount.after = w.releaseCount.before; }, /exactly one resident surface/u],
    [w => { w.releaseCount.after += 1; }, /exactly one resident surface/u],
    [w => { w.after.absent = false; }, /owner or surface survived/u],
    [w => { w.after.disconnected = false; }, /owner or surface survived/u],
    [w => { w.after.drained = false; }, /owner or surface survived/u],
  ]) {
    const row = structuredClone(packet);
    change(row.witness);
    assert.throws(() => run(row), reason);
  }
});

test("a focused or incomplete worker run grants no release observation", () => {
  assert.throws(() => run(packet, { ...attempt, status: 1 }));
  assert.throws(() => run(packet, attempt, [markers[0], markers[1]]), /missing unique completed standing/u);
  assert.throws(() => run(packet, attempt, [...markers, markers[1]]), /missing unique completed standing/u);
  assert.throws(() => run(packet, { ...attempt, after: { ...before, binarySha256: "a".repeat(64) } }), /binding changed/u);
  const pilot = { ...before, pilot: true };
  assert.throws(() => run(packet, { ...attempt, before: pilot, after: pilot }));
});
