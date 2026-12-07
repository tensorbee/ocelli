import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";

import { observeServedAssets, receiptPrefix } from "./workflow-case-receipts.mjs";

const invocation = "segmentation/surface3d-tier-a";
const script = "examples/folder-viewer/tests/browser/segmentation.mjs";
const name = "local-opaque-surface-front-back-clear";
export const opaqueSurfaceControl = "#acquired-seg-apply";
const digest = /^[a-f0-9]{64}$/u;
const nonce = /^[a-f0-9]{32}$/u;
const source = /^2\.25\.25111[123]$/u;
const hash = bytes => createHash("sha256").update(bytes).digest("hex");
const positive = value => Number.isSafeInteger(value) && value > 0;
const byte = value => Number.isInteger(value) && value >= 0 && value <= 255;

function coloredSnapshot(paint, channel) {
  const { centre, covered, width, height, horizontalCentroid } = paint;
  assert.ok(positive(width) && positive(height) && positive(covered) && covered <= width * height &&
    Number.isFinite(horizontalCentroid) && horizontalCentroid >= 0 && horizontalCentroid < width,
  "missing real opaque screenshot");
  assert.ok(centre?.length === 4 && centre.every(byte) && centre[3] === 255 &&
    centre[channel] > 185 && centre[1 - channel] < 65 && centre[2] < 65,
  "wrong opaque mesh colour in physical canvas");
}

function verifySurfaceWitness(control, witness) {
  assert.deepEqual(control, { selector: opaqueSurfaceControl, visible: true, enabled: true },
    "missing real opaque Surface Apply action");
  assert.deepEqual(witness.selection, { file: "Opaque Pair", style: "solid" }, "wrong Surface picker or style");
  assert.equal(witness.observedTier, "A");
  assert.equal(witness.gpu, 1);
  assert.ok(witness.devices?.some(line => /^\[gpucount\] device ok(?: |$)/u.test(line)),
    "missing physical WebGPU device");

  const { frontState, turnedState, refusedState, clearState, first, turned, refused, reset, cleared } = witness;
  for (const state of [frontState, turnedState, refusedState, clearState]) {
    assert.ok(state?.cell === 0 && state.remote === false && state.series === "2.25.251110" &&
      source.test(state.instance) && positive(state.owner?.[0]) && positive(state.owner?.[1]),
    "wrong local MPR source ownership");
    assert.deepEqual(state.owner, frontState.owner, "surface changed its generation or residency");
    assert.equal(state.instance, frontState.instance, "surface changed its underlying acquired frame");
  }
  for (const state of [frontState, turnedState, refusedState]) {
    assert.equal(state.mode, "solid", "surface did not publish in opaque 3D mode");
    assert.deepEqual(state.overlay, [1, true, true], "wrong active Surface selection revision");
  }
  assert.deepEqual([frontState.azimuth, turnedState.azimuth, refusedState.azimuth], [0, 180, 180],
    "the standing half-turn did not settle");
  assert.match(witness.refusal, /\bseg-source\b/u, "missing wrong source refusal");
  assert.deepEqual(clearState.overlay, [2, false, false], "Clear did not retire the selected Surface");
  assert.equal(clearState.mode, "acquired", "Clear did not return to acquired mode");

  coloredSnapshot(first, 0);
  coloredSnapshot(turned, 1);
  coloredSnapshot(refused, 1);
  coloredSnapshot(reset, 0);
  assert.deepEqual(refused.centre, turned.centre, "wrong source refusal changed the opaque canvas");
  assert.deepEqual(cleared, Array.from({ length: 4 }, () => [0, 0, 0, 255]),
    "Clear did not restore the acquired plane pixels");
}

export async function createOpaqueSurfaceObserver({ runId, binary, viewerUrl, observeControl, assets }) {
  assert.match(runId, nonce);
  const servedAssetsSha256 = await observeServedAssets(viewerUrl, assets);
  const binarySha256 = hash(await readFile(binary));
  let control, witness;
  return {
    async reach(page) {
      assert(!control);
      control = await observeControl(page, viewerUrl, page, opaqueSurfaceControl);
    },
    settle(observed) {
      assert(control && !witness);
      verifySurfaceWitness(control, observed);
      witness = observed;
    },
    async finish(print = console.log) {
      assert(witness, "opaque Surface case did not settle");
      assert.equal(await observeServedAssets(viewerUrl, assets), servedAssetsSha256, "Surface served assets changed");
      assert.equal(hash(await readFile(binary)), binarySha256, "Surface release binary changed");
      print(receiptPrefix + JSON.stringify({ runId, invocation, name, binarySha256, servedAssetsSha256, control, witness }));
    },
  };
}

export function normalizeOpaqueSurface(stdout, { before, after, status, signal }) {
  assert.equal(status, 0, "opaque Surface invocation did not pass directly");
  assert.equal(signal, null, "opaque Surface invocation was interrupted");
  assert.deepEqual(after, before, "opaque Surface source or artifact binding changed");
  assert.equal(before.invocation, invocation);
  assert.equal(before.script, script);
  assert.match(before.tree, /^[a-f0-9]{40}$/u);
  assert.match(before.runId, nonce);
  for (const key of ["artifactDigest", "scriptSha256", "binarySha256", "servedAssetsSha256"]) assert.match(before[key], digest);
  const rows = stdout.split(/\r?\n/u).filter(line => line.startsWith(receiptPrefix))
    .map(line => JSON.parse(line.slice(receiptPrefix.length)));
  assert.equal(rows.length, 1, "expected one exact opaque Surface packet");
  const [row] = rows;
  assert.equal(row.name, name);
  for (const key of ["runId", "invocation", "binarySha256", "servedAssetsSha256"]) {
    assert.equal(row[key], before[key], "opaque Surface ran from a different binding");
  }
  verifySurfaceWitness(row.control, row.witness);
  return { binding: { ...before }, viewerEvidence: [{
    workflow: "segmentation-mpr-opaque-surface", invocation, case: name, source: "local", tier: "A", provider: "webgpu",
    control: opaqueSurfaceControl, tree: before.tree, artifactDigest: before.artifactDigest, exit: status,
    settled: true, enabled: true, visible: true, forced: false, outcome: "observed",
    acquisitionMode: "selected-physical-webgpu",
    witness: row.witness,
  }], scopedObservations: [] };
}
