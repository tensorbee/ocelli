import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";

import { observeServedAssets, receiptPrefix } from "./workflow-case-receipts.mjs";

export const histogramInvocation = "histogram/default";
export const histogramScript = "examples/folder-viewer/tests/browser/histogram.mjs";
const name = "local-image-and-rectangle-histograms";
export const imageHistogramControl = "#toggle-inspector";
export const regionHistogramControl = "#tool-rect";
export const histogramScope = "native-histogram-panel";
export const histogramCases = new Map([
  ["histogram-image", { case: "local-image-histogram-follow-frame", control: imageHistogramControl }],
  ["histogram-region", { case: "local-rectangle-histogram-delete", control: regionHistogramControl }],
]);
const digest = /^[a-f0-9]{64}$/u;
const nonce = /^[a-f0-9]{32}$/u;
const hash = bytes => createHash("sha256").update(bytes).digest("hex");
const countsAt = bins => Array.from({ length: 256 }, (_, i) => bins[i] ?? 0);
const imageCaption0 = "Image, 1 / 2, HU, min 5, max 7, bin 0.0078125, 256 values";
const imageCaption1 = "Image, 2 / 2, HU, min 100, max 250, bin 0.5859375, 256 values";
const identity = frame => ["scroll.dcm", "2.25.24801", "2.25.2481", frame];

function checkControl(control, selector) {
  assert.deepEqual(control, { selector, enabled: true, visible: true }, "missing visible enabled histogram action");
}

function checkGraph(graph, frame) {
  assert.deepEqual(graph?.identity, identity(frame), "histogram paints a different local frame");
  assert.equal(graph.visible, true, "histogram canvas is hidden");
  assert.deepEqual(graph.extent, [256, 64], "wrong physical histogram canvas extent");
  assert.equal(graph.aria, graph.caption, "histogram caption is not the displayed canvas label");
  assert.equal(graph.note, "", "histogram ended in a refusal");
  const counts = graph.counts.split(",").map(Number);
  assert.ok(counts.length === 256 && counts.every(count => Number.isSafeInteger(count) && count >= 0) &&
    counts.some(Boolean), "invalid histogram counts");
  const max = Math.max(...counts);
  const heights = counts.map(count => count === 0 ? 0 : Math.max(1, Math.round(count / max * 64)));
  assert.deepEqual(graph.heights, heights, "physical histogram bars do not match the panel counts");
  return counts;
}

function verifyHistogram(witness) {
  checkControl(witness.imageControl, imageHistogramControl);
  checkControl(witness.regionControl, regionHistogramControl);
  assert.deepEqual(witness.inspector, ["closed", "open"], "the real Tools panel was not opened");
  assert.ok(!Object.hasOwn(witness, "tier") && !Object.hasOwn(witness, "provider"),
    "histogram panel proof cannot assign a renderer tier or provider");
  const { second, heldImage, first, region, reply, releasedImage, afterRelease } = witness;
  assert.deepEqual(checkGraph(second, 1), countsAt({ 0: 64, 85: 128, 255: 64 }), "wrong bins for second frame");
  assert.equal(second.caption, imageCaption1);
  assert.deepEqual(heldImage, second, "late frame replaced the drawn histogram");
  assert.deepEqual(checkGraph(first, 0), countsAt({ 0: 128, 255: 128 }), "wrong bins for first frame");
  assert.equal(first.caption, imageCaption0);
  assert.deepEqual(checkGraph(region, 0), reply?.counts, "native rectangle reply differs from the visible bars");
  assert.equal(reply?.status, 200, "rectangle request did not settle successfully");
  assert.equal(reply.shape, "rectangle");
  assert.equal(reply.frame, 0, "rectangle reply belongs to another frame");
  assert.ok(Number.isSafeInteger(reply.count) && reply.count > 0 && reply.count < 256 &&
    reply.counts.reduce((sum, bin) => sum + bin, 0) === reply.count, "rectangle did not select a proper subset of the image");
  assert.match(region.caption, /^Rectangle, 1 \/ 2, HU, /u);
  assert.ok(region.caption.endsWith(`, ${reply.count} values`));
  assert.deepEqual(releasedImage, first, "deleting the selection did not restore the image histogram");
  assert.deepEqual(afterRelease, releasedImage, "late deleted rectangle reply replaced the image histogram");
}

export async function createHistogramReceipt({ runId, url, binary, assets }) {
  assert.match(runId, nonce);
  const servedAssetsSha256 = await observeServedAssets(url, assets);
  const binarySha256 = hash(await readFile(binary));
  return async witness => {
    verifyHistogram(witness);
    assert.equal(await observeServedAssets(url, assets), servedAssetsSha256, "histogram served assets changed");
    assert.equal(hash(await readFile(binary)), binarySha256, "histogram viewer binary changed");
    return receiptPrefix + JSON.stringify({ runId, invocation: histogramInvocation, name, servedAssetsSha256, binarySha256, witness });
  };
}

export function normalizeHistogram(stdout, { before, after, status, signal }) {
  assert.equal(status, 0, "registered histogram suite did not pass directly");
  assert.equal(signal, null, "registered histogram suite was interrupted");
  assert.deepEqual(after, before, "histogram source or artifact binding changed");
  assert.equal(before.invocation, histogramInvocation);
  assert.equal(before.script, histogramScript);
  assert.match(before.tree, /^[a-f0-9]{40}$/u);
  assert.match(before.runId, nonce);
  for (const key of ["artifactDigest", "scriptSha256", "binarySha256", "servedAssetsSha256"]) assert.match(before[key], digest);
  const entries = stdout.split(/\r?\n/u).filter(line => line.startsWith(receiptPrefix))
    .map(line => JSON.parse(line.slice(receiptPrefix.length)));
  assert.equal(entries.length, 1, "expected one exact histogram case packet");
  const [row] = entries;
  assert.equal(row.name, name);
  for (const key of ["runId", "invocation", "binarySha256", "servedAssetsSha256"]) {
    assert.equal(row[key], before[key], "histogram case belongs to a different binding");
  }
  assert.ok(!Object.hasOwn(row, "tier") && !Object.hasOwn(row, "provider"),
    "histogram panel proof cannot assign a renderer tier or provider");
  verifyHistogram(row.witness);
  const { witness } = row;
  const shared = {
    invocation: histogramInvocation, tree: before.tree, artifactDigest: before.artifactDigest, exit: status,
    source: "local", providerScope: histogramScope, runId: row.runId,
    visible: true, enabled: true, settled: true, forced: false, outcome: "observed",
  };
  const routeWitnesses = [
    { inspector: witness.inspector, first: witness.first, second: witness.second, heldImage: witness.heldImage },
    { region: witness.region, reply: witness.reply, releasedImage: witness.releasedImage, afterRelease: witness.afterRelease },
  ];
  const viewerEvidence = [...histogramCases].map(([workflow, action], at) =>
    ({ ...shared, ...action, workflow, routeWitness: routeWitnesses[at] }));
  return { binding: { ...before }, viewerEvidence, scopedObservations: [] };
}

export function verifyHistogramPair(image, region) {
  assert.match(image.runId, nonce);
  assert.equal(image.runId, region.runId, "histograms came from different acquisitions");
  assert.deepEqual(Object.keys(image.routeWitness).sort(), ["first", "heldImage", "inspector", "second"]);
  assert.deepEqual(Object.keys(region.routeWitness).sort(), ["afterRelease", "region", "releasedImage", "reply"]);
  verifyHistogram({
    ...image.routeWitness, ...region.routeWitness,
    imageControl: { selector: image.control, enabled: image.enabled, visible: image.visible },
    regionControl: { selector: region.control, enabled: region.enabled, visible: region.visible },
  });
}
