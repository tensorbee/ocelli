/* global structuredClone */
import assert from "node:assert/strict";
import { test } from "node:test";
import { normalizeSegmentation, remoteSegmentationControl } from "./segmentation-case-receipts.mjs";
import { receiptPrefix } from "./workflow-case-receipts.mjs";

const before = {
  tree: "1".repeat(40), runId: "2".repeat(32), scriptSha256: "3".repeat(64),
  artifactDigest: "4".repeat(64), binarySha256: "5".repeat(64), servedAssetsSha256: "6".repeat(64),
  acquisitionDigest: "7".repeat(64), invocation: "segmentation/remote-segmentation",
  script: "examples/folder-viewer/tests/browser/segmentation.mjs",
};
const direct = { before, after: structuredClone(before), status: 0, signal: null };
const plane = (revision, remoteSelected) => ({
  baseSource: "local", viewport: 0, generation: 1, residency: 2, visible: true, axial: true, index: 2,
  singlePlane: true, revision, remoteSelected, window: [1, 2, "LINEAR"],
});
const row = grey => grey.map(value => [value, value, value, 255]);
const bg = () => row([0, 0, 0, 0]);
const packet = {
  runId: before.runId, invocation: before.invocation, name: "dicomweb-seg-outline-local-axial",
  binarySha256: before.binarySha256, servedAssetsSha256: before.servedAssetsSha256,
  control: { selector: remoteSegmentationControl, visible: true, enabled: true },
  witness: {
    route: "volume-worker-local-mpr",
    overlay: { source: "dicomweb", fetched: 1, stagedIdentity: true },
    controls: { applyHiddenOnSlab: true, clearVisible: true, clearEnabled: true },
    panelVisibility: [false, true, false],
    planes: { baseline: plane(0, false), ready: plane(0, false), applied: plane(1, true), cleared: plane(2, false) },
    before: bg(), outlined: row([0, 255, 0, 0]), cleared: bg(),
  },
};
const log = entry => receiptPrefix + JSON.stringify(entry) + "\n";

test("DICOMweb SEG receipt qualifies only the scoped local axial outline", () => {
  const result = normalizeSegmentation(log(packet), direct);
  assert.deepEqual(result.viewerEvidence, []);
  const [entry] = result.scopedObservations;
  assert.equal(entry.workflow, "segmentation-mpr-remote-outline");
  assert.equal(entry.source, "dicomweb");
  assert.equal(entry.baseSource, "local");
  assert.equal(entry.control, "#remote-segmentation");
  assert.equal(entry.outcome, "scoped-canvas-observed");
  assert.ok(!Object.hasOwn(entry, "tier"));
});

test("DICOMweb SEG receipt rejects wrong control, object, base, slab state, owner and pixels", () => {
  for (const [change, error] of [
    [e => { e.control.enabled = false; }, /apply control was not observed/],
    [e => { e.witness.overlay.stagedIdentity = false; }, /single staged instance/],
    [e => { e.witness.overlay.fetched = 2; }, /single staged instance/],
    [e => { e.witness.controls.applyHiddenOnSlab = false; }, /single-plane eligibility/],
    [e => { e.witness.controls.clearEnabled = false; }, /single-plane eligibility/],
    [e => { e.witness.panelVisibility[0] = true; }, /must not occlude/],
    [e => { e.witness.panelVisibility[1] = false; }, /must not occlude/],
    [e => { e.witness.planes.applied.window[0] = 2; }, /did not retain the applied local MPR window/],
    [e => { e.witness.planes.applied.baseSource = "dicomweb"; }, /retain a local base/],
    [e => { e.witness.planes.applied.index = 1; }, /visible axial plane/],
    [e => { e.witness.planes.ready.singlePlane = false; }, /visible axial plane/],
    [e => { e.witness.planes.ready.generation = 3; }, /retain its local MPR owner/],
    [e => { e.witness.planes.cleared.residency = 3; }, /retain its local MPR owner/],
    [e => { e.witness.planes.cleared.revision = 1; }, /wrong overlay revisions/],
    [e => { e.witness.planes.applied.remoteSelected = false; }, /did not apply and clear/],
    [e => { e.witness.outlined[1][0] = 128; }, /did not physically paint/],
    [e => { e.witness.cleared[1][1] = 255; }, /did not restore/],
    [e => { e.witness.tier = "A"; }, /unqualified remote overlay tier/],
    [e => { e.tier = "A"; }, /unqualified remote overlay tier/],
  ]) {
    const changed = structuredClone(packet);
    change(changed);
    assert.throws(() => normalizeSegmentation(log(changed), direct), error);
  }
});

test("DICOMweb SEG receipt rejects missing case or stale artifact and nonzero browser", () => {
  assert.throws(() => normalizeSegmentation("", direct), /expected one exact segmentation case/);
  assert.throws(() => normalizeSegmentation(log(packet), { ...direct, status: 1 }), /did not pass directly/);
  assert.throws(() => normalizeSegmentation(log(packet), { ...direct, signal: "SIGTERM" }), /interrupted/);
  assert.throws(() => normalizeSegmentation(log(packet), { ...direct, after: { ...before, runId: "f".repeat(32) } }),
    /source or artifact binding changed/);
});

function withRenderer(tier) {
  const exact = structuredClone(packet);
  const owner = { viewport: 0, generation: 1, series: 5, residency: 2 };
  for (const plane of Object.values(exact.witness.planes)) plane.series = owner.series;
  exact.witness.providerDraws = [1, 2].map(revision => ({
    owner: { ...owner }, id: 19 + revision, revision, style: revision === 1 ? 2 : 0,
    remote: revision === 1, epoch: 2, tier,
    webgpu: tier === "A" ? { adapter: "apple metal-3", fallback: false, submissions: 1 } : null,
    webgl2: tier === "B" ? { renderer: "ANGLE Apple Metal", copies: 1 } : null,
  }));
  return exact;
}

test("standing DICOMweb SEG ties physical A or B apply and clear to the same local axial owner", () => {
  for (const [tier, provider] of [["A", "webgpu"], ["B", "webgl2"]]) {
    const result = normalizeSegmentation(log(withRenderer(tier)), direct);
    assert.deepEqual(result.scopedObservations, []);
    const [entry] = result.viewerEvidence;
    assert.deepEqual([entry.workflow, entry.invocation, entry.source, entry.baseSource, entry.tier, entry.provider, entry.outcome],
      ["segmentation-mpr-remote-outline", before.invocation, "dicomweb", "local", tier, provider, "observed"]);
  }
});

test("a stale draw, CPU, software, no physical draw, or different local series cannot qualify a raster row", () => {
  for (const [tier, change, error] of [
    ["C", () => {}, /consistent GPU renderer/],
    ["A", e => { e.witness.providerDraws[0] = null; }, /consistent GPU renderer/],
    ["A", e => { e.witness.providerDraws[1].epoch++; }, /device changed/],
    ["A", e => { e.witness.providerDraws[0].owner.series++; }, /retain the selected local series/],
    ["A", e => { e.witness.planes.applied.series++; }, /changed its addressed local series/],
    ["A", e => { e.witness.providerDraws[0].owner.viewport++; }, /different viewport/],
    ["A", e => { e.witness.providerDraws[1].style = 2; }, /actual outline or clear/],
    ["A", e => { e.witness.providerDraws[0].webgpu.submissions = 0; }, /no physical WebGPU/],
    ["B", e => { e.witness.providerDraws[1].webgl2.renderer = "ANGLE Apple SwiftShader"; }, /no physical WebGL2/],
    ["B", e => { e.witness.providerDraws[1].webgl2.copies = 0; }, /no physical WebGL2/],
  ]) {
    const exact = withRenderer(tier);
    change(exact);
    assert.throws(() => normalizeSegmentation(log(exact), direct), error);
  }
});
