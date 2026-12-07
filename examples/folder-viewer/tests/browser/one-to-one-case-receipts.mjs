import assert from "node:assert/strict";
import { Buffer } from "node:buffer";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";

import { observeServedAssets, receiptPrefix } from "./workflow-case-receipts.mjs";

export const oneToOneCase = {
  workflow: "stack-one-to-one",
  invocation: "one-to-one/default",
  script: "examples/folder-viewer/tests/browser/one-to-one.mjs",
  case: "local-stack-one-to-one-square-pixels",
};
export const oneToOneControl = "#one-to-one";
const provider = "native-canvas-2d";
const sha = /^[a-f0-9]{64}$/u;
const runIdPattern = /^[a-f0-9]{32}$/u;
// Exact grayscale bytes of the existing F-204 square fixture P (128 x 96).
const expectedPixels = "9609e44f14a1a10f10e7a527fb850d526c606247058afc37184ec27ee147088e";

function sha256(bytes) {
  return createHash("sha256").update(bytes).digest("hex");
}

export function oneToOnePixelDigest(bytes) {
  return sha256(Buffer.from(bytes));
}

function checkObservation(control, witness) {
  assert.deepEqual(control, { selector: oneToOneControl, visible: true, enabled: true },
    "real one-to-one toolbar action was not observed");
  verifyOneToOne(witness);
}

export function verifyOneToOne(witness) {
  assert.equal(witness?.provider, provider, "not the native stack Canvas2D route");
  assert.deepEqual(witness.identity, ["f204-p.dcm", "2.25.21340", "2.25.21341", 0],
    "wrong painted local fixture");
  assert.deepEqual(witness.modes, ["fit", "one"], "one-to-one toolbar action did not settle");
  const [prior, settled] = witness.revisions ?? [];
  assert.ok(Number.isSafeInteger(prior) && prior > 0 && Number.isSafeInteger(settled) && settled > prior,
    "one-to-one action did not publish a new raster");
  assert.equal(witness.dpr, 2, "wrong square-pixel screenshot device scale");
  assert.deepEqual(witness.extent, [128, 96], "wrong physical square-pixel extent");
  assert.equal(witness.pixelCount, 128 * 96, "incomplete square-pixel screenshot");
  assert.equal(witness.pixelSha256, expectedPixels, "square-pixel screenshot differs from the stored fixture");
  assert.ok(!Object.hasOwn(witness, "tier"), "native canvas proof cannot assign a tier");
}

export async function createOneToOneReceipt({ runId, binary, url, assets }) {
  assert.match(runId, runIdPattern);
  const binarySha256 = sha256(await readFile(binary));
  const servedAssetsSha256 = await observeServedAssets(url, assets);
  return async ({ control, witness }) => {
    checkObservation(control, witness);
    assert.equal(sha256(await readFile(binary)), binarySha256, "one-to-one release binary changed");
    assert.equal(await observeServedAssets(url, assets), servedAssetsSha256, "one-to-one served assets changed");
    return receiptPrefix + JSON.stringify({
      runId, invocation: oneToOneCase.invocation, name: oneToOneCase.case, binarySha256, servedAssetsSha256, control, witness,
    });
  };
}

export function normalizeOneToOne(stdout, { before, after, status, signal }) {
  assert.equal(status, 0, "registered one-to-one suite did not pass directly");
  assert.equal(signal, null, "registered one-to-one suite was interrupted");
  assert.deepEqual(after, before, "one-to-one source or artifact binding changed");
  assert.equal(before.invocation, oneToOneCase.invocation);
  assert.equal(before.script, oneToOneCase.script);
  assert.match(before.tree, /^[a-f0-9]{40}$/u);
  assert.match(before.runId, runIdPattern);
  for (const field of ["artifactDigest", "scriptSha256", "binarySha256", "servedAssetsSha256"]) {
    assert.match(before[field], sha);
  }
  const entries = stdout.split(/\r?\n/u).filter(line => line.startsWith(receiptPrefix))
    .map(line => JSON.parse(line.slice(receiptPrefix.length)));
  assert.equal(entries.length, 1, "expected one registered square-pixel case");
  const [entry] = entries;
  assert.equal(entry.name, oneToOneCase.case);
  for (const key of ["runId", "invocation", "binarySha256", "servedAssetsSha256"]) {
    assert.equal(entry[key], before[key], "one-to-one case belongs to another binding");
  }
  assert.ok(!Object.hasOwn(entry, "tier"), "native canvas proof cannot assign a tier");
  checkObservation(entry.control, entry.witness);
  const { invocation, workflow, case: name } = oneToOneCase;
  return { binding: { ...before }, viewerEvidence: [{
    invocation, case: name, workflow, source: "local", providerScope: "stack-ui-canvas",
    control: oneToOneControl, tree: before.tree, artifactDigest: before.artifactDigest, exit: status,
    visible: true, enabled: true, settled: true, forced: false, outcome: "observed",
    routeWitness: entry.witness,
  }], scopedObservations: [] };
}
