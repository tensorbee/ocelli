import assert from "node:assert/strict";
import { test } from "node:test";

import { normalizeOpaqueSurface, opaqueSurfaceControl } from "./opaque-surface-case-receipts.mjs";
import { receiptPrefix } from "./workflow-case-receipts.mjs";

const copy = value => JSON.parse(JSON.stringify(value));
const before = {
  tree: "1".repeat(40), runId: "2".repeat(32), scriptSha256: "3".repeat(64),
  artifactDigest: "4".repeat(64), binarySha256: "5".repeat(64), servedAssetsSha256: "6".repeat(64),
  invocation: "segmentation/surface3d-tier-a", script: "examples/folder-viewer/tests/browser/segmentation.mjs",
};
const direct = { before, after: copy(before), status: 0, signal: null };
const state = {
  cell: 0, remote: false, series: "2.25.251110", instance: "2.25.251111",
  owner: [3, 1], mode: "solid", overlay: [1, true, true], azimuth: 0,
};
const red = { centre: [255, 0, 0, 255], covered: 500, width: 700, height: 600, horizontalCentroid: 300 };
const green = { ...red, centre: [0, 255, 0, 255] };
const row = {
  ...before, name: "local-opaque-surface-front-back-clear",
  control: { selector: opaqueSurfaceControl, visible: true, enabled: true },
  witness: {
    observedTier: "A", gpu: 1, devices: ["[gpucount] device ok ocelli device"],
    selection: { file: "Opaque Pair", style: "solid" },
    frontState: state, turnedState: { ...state, azimuth: 180 }, refusedState: { ...state, azimuth: 180 },
    clearState: { ...state, mode: "acquired", overlay: [2, false, false] },
    first: red, turned: green, refused: copy(green), reset: copy(red),
    refusal: "The MPR segmentation selection was refused (seg-source).",
    cleared: Array.from({ length: 4 }, () => [0, 0, 0, 255]),
  },
};
const output = value => receiptPrefix + JSON.stringify(value);
const normalize = (value = row, acquisition = direct) => normalizeOpaqueSurface(output(value), acquisition);

test("records the deliberately selected physical WebGPU route", () => {
  const result = normalize();
  assert.deepEqual(result.scopedObservations, []);
  const [record] = result.viewerEvidence;
  assert.equal(record.workflow, "segmentation-mpr-opaque-surface");
  assert.equal(record.source, "local");
  assert.equal(record.tier, "A");
  assert.equal(record.provider, "webgpu");
  assert.equal(record.forced, false);
  assert.equal(record.control, opaqueSurfaceControl);
  assert.equal(record.acquisitionMode, "selected-physical-webgpu");
});

test("refuses planar, hidden, unsupported renderer and altered physical surface evidence", () => {
  for (const [change, error] of [
    [value => { value.control.enabled = false; }, /real opaque Surface Apply/],
    [value => { value.witness.selection.style = "outline"; }, /wrong Surface picker or style/],
    [value => { value.witness.devices = ["[gpucount] WebGL2 Apple"]; }, /missing physical WebGPU/],
    [value => { value.witness.gpu = 0; }, /Expected values to be strictly equal/],
    [value => { value.witness.frontState.mode = "acquired"; }, /opaque 3D mode/],
    [value => { value.witness.turnedState.owner[1] += 1; }, /changed its generation or residency/],
    [value => { value.witness.refusedState.remote = true; }, /wrong local MPR source/],
    [value => { value.witness.turnedState.azimuth = 0; }, /half-turn did not settle/],
    [value => { value.witness.turned.centre = [255, 0, 0, 255]; }, /wrong opaque mesh colour/],
    [value => { value.witness.refused.centre = [0, 220, 0, 255]; }, /refusal changed the opaque canvas/],
    [value => { value.witness.refusal = "seg-surface"; }, /wrong source refusal/],
    [value => { value.witness.cleared[0] = [12, 12, 12, 255]; }, /restore the acquired plane pixels/],
  ]) {
    const altered = copy(row);
    change(altered);
    assert.throws(() => normalize(altered), error);
  }
});

test("requires direct completion, original bindings, and one named packet", () => {
  assert.throws(() => normalizeOpaqueSurface("ordinary gate passed", direct), /one exact opaque/);
  assert.throws(() => normalizeOpaqueSurface(output(row) + "\n" + output(row), direct), /one exact opaque/);
  assert.throws(() => normalize({ ...row, runId: "f".repeat(32) }), /different binding/);
  assert.throws(() => normalize(row, { ...direct, after: { ...before, binarySha256: "f".repeat(64) } }),
    /source or artifact binding changed/);
  assert.throws(() => normalize(row, { ...direct, status: 1 }), /did not pass directly/);
});
