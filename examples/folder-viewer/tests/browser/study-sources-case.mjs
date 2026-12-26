import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { observeServedAssets, receiptPrefix } from "./workflow-case-receipts.mjs";
import { instances, series, slideInstance, slideSeries, study } from "./study-source-fixtures.mjs";

export const studySourcesCase = Object.freeze({
  workflow: "multi-archive-study", invocation: "study-sources/default",
  case: "multi-archive-study-results", script: "examples/folder-viewer/tests/browser/study-sources.mjs",
  source: "dicomweb", control: "[data-study-browse]", providerScope: "study-sources",
});

export function verifyStudySources(witness) {
  const [images, annotations, ai] = witness.archiveRequests;
  assert.equal(witness.measurementPath, "M1.5 2.5L5.5 2.5");
  assert.equal(witness.aiPath, "M3 1L4 1 M3 2L4 2 M3 1L3 2 M4 1L5 1 M5 1L5 2 M4 2L5 2");
  assert.equal(witness.microscopyPath, "M110 90L230 90L230 200L110 200Z");
  assert.equal(witness.cobbPath, "M1.5 1.5L5.5 1.5 M2.5 2.5L4.5 3.5");
  assert(witness.rotated && witness.retired && witness.panAndRecovery && witness.resizeRetired);
  const path = (archiveSeries, instance) => `/studies/${study}/series/${archiveSeries}/instances/${instance}`;
  assert(images.includes(path(series.image, instances.image)));
  assert(images.includes(path(slideSeries, slideInstance) + "/frames/1"));
  assert(annotations.includes(path(series.annotations, instances.ann)));
  assert(annotations.includes(path(series.annotations, instances.wrongAnn)));
  assert(annotations.includes(path(series.annotations, instances.cobb)));
  assert.equal(annotations.filter(value => value === path(series.annotations, instances.sr)).length, 1);
  assert(annotations.includes(path(series.annotations, instances.wrong)));
  assert(annotations.includes(path(series.annotations, instances.delayed)));
  assert(ai.includes(path(series.ai, instances.seg)));
  assert(annotations.every(value => value === `/studies/${study}/series`
    || value.startsWith(path(series.annotations, "").replace(/\/$/u, ""))));
  assert(ai.every(value => value === `/studies/${study}/series`
    || value.startsWith(path(series.ai, "").replace(/\/$/u, ""))));
}

export async function printStudySources({ runId, binary, viewerUrl, action, witness }) {
  const assets = JSON.parse(await readFile(process.env.OCELLI_WORKFLOW_RECEIPTS_ASSETS, "utf8"));
  verifyStudySources(witness);
  console.log(receiptPrefix + JSON.stringify({
    invocation: studySourcesCase.invocation, name: studySourcesCase.case,
    runId, action, witness, binarySha256: createHash("sha256").update(await readFile(binary)).digest("hex"),
    servedAssetsSha256: await observeServedAssets(viewerUrl, assets),
  }));
}

export function normalizeStudySources(stdout, { before, after, status, signal }) {
  assert.deepEqual([status, signal], [0, null]);
  assert.deepEqual(before, after);
  const entry = studySourcesCase;
  assert.deepEqual([before.invocation, before.script], [entry.invocation, entry.script]);
  const packets = stdout.split(/\r?\n/u).filter(line => line.startsWith(receiptPrefix));
  assert.equal(packets.length, 1);
  const packet = JSON.parse(packets[0].slice(receiptPrefix.length));
  for (const key of ["invocation", "runId", "binarySha256", "servedAssetsSha256"]) assert.equal(packet[key], before[key]);
  assert.equal(packet.name, entry.case);
  assert.deepEqual(packet.action, { selector: entry.control, visible: true, enabled: true });
  verifyStudySources(packet.witness);
  return { binding: before, viewerEvidence: [{
    ...entry, tree: before.tree, artifactDigest: before.artifactDigest,
    exit: status, settled: true, visible: true, enabled: true, forced: false, outcome: "observed",
    routeWitness: packet.witness,
  }], scopedObservations: [] };
}
