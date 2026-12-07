import assert from "node:assert/strict";
import { createHash, randomUUID } from "node:crypto";
import { readFile } from "node:fs/promises";
import { observeImagesControl } from "./rendered-workflows.mjs";
import { querySlabProvider, slabProviderSource, verifySlabWitness } from "./slab-case-receipts.mjs";
import { observeServedAssets, receiptPrefix } from "./workflow-case-receipts.mjs";

export const remoteSlabInvocation = "slab/remote-four-blends";
const script = "examples/folder-viewer/tests/browser/slab.mjs";
const name = "dicomweb-axial-four-blends";
const control = ".mpr-thickness";
export const remoteSlabCase = Object.freeze({
  invocation: remoteSlabInvocation, script, args: ["--remote-four-blends"], case: name,
  source: "dicomweb", tier: "A", control,
});
const digest = /^[a-f0-9]{64}$/u;

export function verifyRemoteSlab(witness) {
  const { identity, acquired, returned, frames, instanceGets, afterGets, staged, ...gpu } = witness;
  assert.deepEqual(identity, ["2.25.2031200", "2.25.2031201", "2.25.2031201.7"]);
  const { ownership } = acquired;
  assert.deepEqual(acquired, returned, "Stack did not return to the same DICOMweb frame");
  assert.equal(acquired.frame, 0);
  assert(Array.isArray(ownership) && ownership.length === 3 &&
    ownership.every(value => Number.isSafeInteger(value) && value >= 0), "missing DICOMweb acquired owner");
  assert.deepEqual(instanceGets, Array.from({ length: 12 }, (_, i) => identity[1] + "." + (i + 1)).sort(),
    "the positive case did not retrieve the exact DICOMweb series once");
  assert.deepEqual(afterGets, instanceGets, "blend controls refetched the DICOMweb series");
  // The staging positions follow lexical SOP order. Named Axial independently
  // uses geometric depth, so the .7 SOP stages at 9 but renders at axial 6.
  assert.equal(staged.length, instanceGets.length);
  assert.equal(new Set(staged.map(entry => entry.id)).size, staged.length);
  for (const [index, entry] of [...staged].sort((a, b) => a.index - b.index).entries()) {
    assert(Number.isSafeInteger(entry.id) && entry.id > 0);
    assert.deepEqual([entry.index, entry.series, entry.identity],
      [index, gpu.owner.series, [identity[0], identity[1], instanceGets[index]]],
      "the acknowledged staging address belongs to the wrong synthetic SOP");
    assert.deepEqual(entry.ack, { id: entry.id, index, series: gpu.owner.series, ok: true },
      "the volume worker did not acknowledge the exact staged DICOMweb slice");
  }
  const selectedStagedIndex = instanceGets.indexOf(identity[2]);
  assert.equal(selectedStagedIndex, 9);
  for (const frame of frames) {
    assert.deepEqual(frame.remote, { identity, ownership, ready: true, sourceMatches: true, selectedStagedIndex });
  }
  // Reuse the standing exact slab event/byte and physical provider checks
  // after pinning the distinct DICOMweb source on every real publication.
  verifySlabWitness("A", { ...gpu, frames }, { local: false });
}

export async function createRemoteSlabReceipt({ runId, assets, binary, viewerUrl }) {
  if (runId) assert.match(runId, /^[a-f0-9]{32}$/u);
  const channel = "f262-remote-slab-" + (runId || randomUUID());
  const servedAssetsSha256 = runId && await observeServedAssets(viewerUrl, assets);
  let action;
  return {
    workerSource(source) {
      if (runId) assert.equal(createHash("sha256").update(source).digest("hex"), assets["/volume-worker.js"]);
      return slabProviderSource(channel);
    },
    provider(page, tier, owner) {
      assert.equal(tier, "A");
      return querySlabProvider(page, channel, owner);
    },
    async reach(page) {
      action = await observeImagesControl(page, viewerUrl, page.locator('.cell[data-cell="0"]'), control);
    },
    async finish(witness) {
      assert.deepEqual(action, { selector: control, visible: true, enabled: true });
      verifyRemoteSlab(witness);
      if (!runId) return;
      assert.equal(await observeServedAssets(viewerUrl, assets), servedAssetsSha256);
      const binarySha256 = createHash("sha256").update(await readFile(binary)).digest("hex");
      console.log(receiptPrefix + JSON.stringify({
        runId, invocation: remoteSlabInvocation, name, binarySha256, servedAssetsSha256, action, witness,
      }));
    },
  };
}

export function normalizeRemoteSlab(stdout, { before, after, status, signal, sealedRegistration }) {
  assert.deepEqual([status, signal], [0, null]);
  assert.deepEqual(before, after);
  assert.equal(before.invocation, remoteSlabInvocation);
  assert.equal(before.script, script);
  assert.match(before.tree, /^[a-f0-9]{40}$/u);
  assert.match(before.runId, /^[a-f0-9]{32}$/u);
  for (const key of ["artifactDigest", "acquisitionDigest", "scriptSha256", "binarySha256", "servedAssetsSha256"]) {
    assert.match(before[key], digest);
  }
  const packets = stdout.split(/\r?\n/u).filter(line => line.startsWith(receiptPrefix));
  assert.equal(packets.length, 1);
  const packet = JSON.parse(packets[0].slice(receiptPrefix.length));
  for (const key of ["invocation", "runId", "binarySha256", "servedAssetsSha256"]) assert.equal(packet[key], before[key]);
  assert.equal(packet.name, name);
  assert.deepEqual(packet.action, { selector: control, visible: true, enabled: true });
  verifyRemoteSlab(packet.witness);
  const observation = {
    workflow: "mpr-thick-slab", invocation: remoteSlabInvocation, case: name, source: "dicomweb",
    control, tier: "A", provider: "webgpu", tree: before.tree, artifactDigest: before.artifactDigest,
    exit: status, settled: true, visible: true, enabled: true, forced: false, routeWitness: packet.witness,
  };
  if (sealedRegistration) {
    // The acquisition driver supplies this only after validating the exact
    // complete standing seal and comparing the raw started command.
    assert.deepEqual(sealedRegistration, {
      tree: before.tree, artifactDigest: before.artifactDigest, harnessTree: before.tree,
      invocation: remoteSlabInvocation, script, args: remoteSlabCase.args, scriptSha256: before.scriptSha256,
      status: "completed", direct: { status: 0, signal: null },
    }, "missing exact completed standing DICOMweb slab command proof");
    return { binding: before, viewerEvidence: [{ ...observation, outcome: "observed" }], scopedObservations: [] };
  }
  return { binding: before, viewerEvidence: [], scopedObservations: [{
    ...observation, outcome: "supplemental-physical-observed",
    reason: "No exact completed standing DICOMweb slab command proof accompanies this observation.",
  }] };
}
