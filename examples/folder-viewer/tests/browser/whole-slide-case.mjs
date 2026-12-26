import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { observeServedAssets, receiptPrefix } from "./workflow-case-receipts.mjs";

export const slideCase = Object.freeze({
  workflow: "whole-slide-frames", invocation: "whole-slide/default", case: "whole-slide-visible-frame-lifecycle",
  script: "examples/folder-viewer/tests/browser/whole-slide.mjs", source: "dicomweb",
  control: "#remote-slide", providerScope: "slide-canvas",
});

export const mixedCase = Object.freeze({
  workflow: "mixed-slide-volume", invocation: "whole-slide/mixed", case: "mixed-slide-volume-lifecycle",
  script: slideCase.script, source: "dicomweb", control: "#mixed-compare", providerScope: "mixed-scene",
});

export const correlationCase = Object.freeze({
  workflow: "cross-modality-point", invocation: "whole-slide/correlation", case: "cross-modality-point-correlation",
  script: slideCase.script, source: "dicomweb", control: "#correlation-place", providerScope: "point-correlation",
});

export function verifyCorrelation(witness) {
  assert.deepEqual(witness.points, [
    "Slide (5.50, 4.00, 0.00) mm. Volume (10.00, 21.00, 0.00) mm LPS.",
    "Slide (5.50, 4.00, 0.00) mm. Volume (20.00, 14.00, 5.00) mm LPS.",
    "Slide (5.50, 3.00, 0.00) mm. Volume (21.00, 14.00, 5.00) mm LPS.",
  ]);
  assert.equal(witness.destinationSlice, 2);
  assert.equal(witness.wrongFrameRefused, true);
  assert.equal(witness.retired, true);
  assert.equal(witness.edgeRefused, true);
  assert.equal(witness.duplicateRetained, true);
  assert.equal(witness.rotated, true);
  assert.equal(witness.recovered, true);
  assert.match(witness.servedSlideSha256, sha);
}

const cases = [slideCase, mixedCase, correlationCase];

function verify(entry, witness) {
  if (entry === correlationCase) verifyCorrelation(witness);
  else if (entry === mixedCase) verifyMixed(witness);
  else verifySlide(witness);
}

export function verifyMixed(witness) {
  assert.deepEqual(witness.slidePixel, [20, 180, 40]);
  assert.deepEqual(witness.cells, [0, 1, 5, 4, 1]);
  assert.equal(witness.volumeSource, "generated");
  assert(witness.sliceChanged && witness.independent && witness.refused && witness.retired
    && witness.volumeRefused && witness.stackWindowRetained && witness.timepointRefused && witness.heldVolume && witness.volumeReleased && witness.slidePlanAborted && witness.focusRetained);
  assert.match(witness.servedSlideSha256, sha);
}

const prefix = "/studies/2.25.1441/series/2.25.1442";
const fine = prefix + "/instances/2.25.1443/frames/";
const coarse = prefix + "/instances/2.25.1444/frames/";
const sha = /^[a-f0-9]{64}$/u;
const hash = (bytes) => createHash("sha256").update(bytes).digest("hex");

export function verifySlide(witness) {
  assert.deepEqual(witness.initialRequests, [prefix + "/metadata", coarse + "1", coarse + "2"].sort());
  assert(witness.zoomRequests.includes(fine + "2") && !witness.zoomRequests.includes(fine + "1"));
  assert(witness.requests.includes(fine + "1") && witness.requests.every((path) =>
    path === prefix + "/metadata" || /^\/studies\/2\.25\.1441\/series\/2\.25\.1442\/instances\/2\.25\.144[346]\/frames\/[1-9]\d*$/u.test(path)));
  assert.equal(witness.coarseBeforeFit, 2);
  assert.equal(witness.coarseAfterFit, witness.coarseBeforeFit);
  assert(witness.delayedCount > 0);
  assert.equal(witness.retriedLevel, "0");
  assert.equal(witness.closed, true);
  assert.equal(witness.planRefused, true);
  assert.equal(witness.opticsRequests.length, 2);
  for (const requests of witness.opticsRequests) {
    assert(requests.length > 1);
    assert(!requests.some((path) => path.includes(coarse)));
  }
  assert.deepEqual(witness.cached, { before: 200, bad: 400, after: 200, unchanged: true });
  assert.deepEqual(witness.colors, [
    [20, 180, 40], [20, 170, 190], [220, 15, 25], [17, 21, 27], [15, 25, 220], [125, 31, 180],
    [17, 21, 27], [20, 180, 40], [17, 21, 27], [220, 15, 25], [17, 21, 27],
  ]);
  assert.deepEqual(witness.colour, {
    coarse: [0, 255, 72], fine: [239, 69, 88], revisited: [0, 255, 72],
    profileRequests: 1, refused: [20, 180, 40],
    notice: "Some visible ICC profiles could not be applied.", foreignRequests: 0,
    displayProfile: [20, 180, 40], displayNotice: "Some visible ICC profiles could not be applied.",
  });
  assert.deepEqual(witness.blend, {
    coarse: [190, 192, 225], fine: [190, 192, 225], revisited: [190, 192, 225],
    adjusted: [189, 170, 207], refused: [190, 143, 137],
    archiveShown: true, gainRequests: 0, fitRequests: 0, aborted: true,
    rollback: true, cameraRollback: true, disabledRequests: 0, strictWide: [0, 3, 6],
    partialNotice: "Some visible channel tiles or archive colours are unavailable.",
    refusalNotice: "Some visible channel tiles or archive colours are unavailable.",
  });
  assert.match(witness.servedSlideSha256, sha);
}

export async function observeSlideProduct(viewerUrl, assets) {
  const servedAssetsSha256 = await observeServedAssets(viewerUrl, assets);
  const asset = await fetch(new URL("/slide-view.js", viewerUrl), { redirect: "error" });
  assert.equal(asset.status, 200);
  return { servedAssetsSha256, servedSlideSha256: hash(new Uint8Array(await asset.arrayBuffer())) };
}

export async function printSlide({ runId, binary, product, action, witness, print = console.log }) {
  assert.match(runId, /^[a-f0-9]{32}$/u);
  const entry = cases.find(item => process.argv.includes("--" + item.invocation.split("/")[1])) ?? slideCase;
  verify(entry, witness);
  print(receiptPrefix + JSON.stringify({
    invocation: entry.invocation, name: entry.case, runId, action, witness,
    binarySha256: hash(await readFile(binary)), servedAssetsSha256: product.servedAssetsSha256,
  }));
}

export function normalizeSlide(stdout, { before, after, status, signal }) {
  assert.deepEqual([status, signal], [0, null]);
  assert.deepEqual(before, after);
  const entry = cases.find(item => item.invocation === before.invocation);
  assert(entry);
  assert.deepEqual([before.invocation, before.script], [entry.invocation, entry.script]);
  assert.match(before.tree, /^[a-f0-9]{40}$/u);
  for (const key of ["artifactDigest", "acquisitionDigest", "scriptSha256", "binarySha256", "servedAssetsSha256"]) {
    assert.match(before[key], sha);
  }
  const packets = stdout.split(/\r?\n/u).filter((line) => line.startsWith(receiptPrefix));
  assert.equal(packets.length, 1);
  const packet = JSON.parse(packets[0].slice(receiptPrefix.length));
  for (const key of ["invocation", "runId", "binarySha256", "servedAssetsSha256"]) assert.equal(packet[key], before[key]);
  assert.equal(packet.name, entry.case);
  assert.deepEqual(packet.action, { selector: entry.control, visible: true, enabled: true });
  verify(entry, packet.witness);
  return { binding: before, viewerEvidence: [{
    ...entry, tree: before.tree, artifactDigest: before.artifactDigest,
    exit: status, settled: true, visible: true, enabled: true, forced: false, outcome: "observed",
    routeWitness: packet.witness,
  }], scopedObservations: [] };
}
