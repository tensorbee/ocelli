import { validateInventory } from "./workflow-coverage.mjs";
import assert from "node:assert/strict";
import { test } from "node:test";

import { imageHistogramControl, normalizeHistogram, regionHistogramControl } from "./histogram-case-receipts.mjs";
import { receiptPrefix } from "./workflow-case-receipts.mjs";

const clone = value => JSON.parse(JSON.stringify(value));
const before = {
  tree: "1".repeat(40), runId: "2".repeat(32), scriptSha256: "3".repeat(64), artifactDigest: "4".repeat(64),
  binarySha256: "5".repeat(64), servedAssetsSha256: "6".repeat(64),
  invocation: "histogram/default", script: "examples/folder-viewer/tests/browser/histogram.mjs",
};
const direct = { before, after: clone(before), status: 0, signal: null };
const bins = values => Array.from({ length: 256 }, (_, i) => values[i] ?? 0);
const graph = (frame, caption, counts, heights) => ({
  identity: ["scroll.dcm", "2.25.24801", "2.25.2481", frame], visible: true, extent: [256, 64],
  caption, aria: caption, note: "", counts: counts.join(","), heights,
});
const first = graph(0, "Image, 1 / 2, HU, min 5, max 7, bin 0.0078125, 256 values",
  bins({ 0: 128, 255: 128 }), bins({ 0: 64, 255: 64 }));
const second = graph(1, "Image, 2 / 2, HU, min 100, max 250, bin 0.5859375, 256 values",
  bins({ 0: 64, 85: 128, 255: 64 }), bins({ 0: 32, 85: 64, 255: 32 }));
const regionCounts = bins({ 0: 40, 255: 20 });
const region = graph(0, "Rectangle, 1 / 2, HU, min 5, max 7, bin 0.0078125, 60 values",
  regionCounts, bins({ 0: 64, 255: 32 }));
const control = selector => ({ selector, visible: true, enabled: true });
const packet = {
  name: "local-image-and-rectangle-histograms", runId: before.runId, invocation: before.invocation,
  binarySha256: before.binarySha256, servedAssetsSha256: before.servedAssetsSha256,
  witness: {
    imageControl: control(imageHistogramControl), regionControl: control(regionHistogramControl),
    inspector: ["closed", "open"], first, second, heldImage: clone(second),
    region, reply: { status: 200, shape: "rectangle", frame: 0, count: 60, counts: regionCounts },
    releasedImage: clone(first), afterRelease: clone(first),
  },
};
const output = entry => receiptPrefix + JSON.stringify(entry);
const normalize = (entry = packet, acquisition = direct) => normalizeHistogram(output(entry), acquisition);

test("binds separate local image and rectangle panel controls without inferring any tier", () => {
  const result = normalize();
  assert.deepEqual(result.scopedObservations, []);
  assert.deepEqual(result.viewerEvidence.map(row => [row.workflow, row.control, row.source, row.providerScope, row.outcome]), [
    ["histogram-image", "#toggle-inspector", "local", "native-histogram-panel", "observed"],
    ["histogram-region", "#tool-rect", "local", "native-histogram-panel", "observed"],
  ]);
  assert.ok(result.viewerEvidence.every(row => !Object.hasOwn(row, "tier") && !Object.hasOwn(row, "provider")));
});

test("rejects hidden controls, foreign frame, wrong physical bars, and stale graph replacement", () => {
  for (const [alter, error] of [
    [row => { row.witness.imageControl.visible = false; }, /visible enabled histogram action/],
    [row => { row.witness.inspector = ["open", "closed"]; }, /Tools panel was not opened/],
    [row => { row.witness.second.identity[3] = 0; }, /different local frame/],
    [row => { row.witness.first.heights[0] = 0; }, /physical histogram bars/],
    [row => { row.witness.heldImage = clone(row.witness.first); }, /late frame replaced/],
    [row => { row.witness.regionControl.selector = "#tool-length"; }, /visible enabled histogram action/],
    [row => { row.witness.reply.counts[0] -= 1; }, /reply differs from the visible bars/],
    [row => { row.witness.afterRelease = clone(row.witness.region); }, /late deleted rectangle/],
    [row => { row.witness.tier = "C"; }, /cannot assign a renderer tier/],
    [row => { row.provider = "cpu"; }, /cannot assign a renderer tier or provider/],
    [row => { row.witness.provider = "webgpu"; }, /cannot assign a renderer tier or provider/],
  ]) {
    const altered = clone(packet);
    alter(altered);
    assert.throws(() => normalize(altered), error);
  }
});

test("requires original artifact and direct success with exactly one named packet", () => {
  assert.throws(() => normalizeHistogram("ordinary suite passed", direct), /one exact histogram case packet/);
  assert.throws(() => normalizeHistogram(output(packet) + "\n" + output(packet), direct), /one exact histogram case packet/);
  assert.throws(() => normalize({ ...packet, runId: "f".repeat(32) }), /different binding/);
  assert.throws(() => normalize(packet, { ...direct, after: { ...before, binarySha256: "f".repeat(64) } }), /binding changed/);
  assert.throws(() => normalize(packet, { ...direct, status: 1 }), /did not pass directly/);
});

function catalogueFixture() {
  const { viewerEvidence } = normalize();
  const tiers = Object.fromEntries(["A", "B", "C"].map(tier => [
    tier, { state: "unmeasured", reason: "No renderer measurement." },
  ]));
  const reference = { method: "unverified", version: "5.8.2", claim: "Synthetic histogram", reason: "No paired result." };
  const workflows = viewerEvidence.map(({ workflow, control, invocation, case: name, source, providerScope }) => ({
    workflow, control, moreRow: "image-histogram", delivery: "partial", sources: ["local"], tiers, reference,
    features: ["F-248"], cases: [{ invocation, script: before.script, case: name, source, providerScope }],
  }));
  return {
    expectedTree: before.tree, tree: before.tree, artifactDigest: before.artifactDigest,
    workflows, renderedRows: workflows.map(({ workflow, moreRow, sources, delivery }) =>
      ({ workflow, moreRow, sources, delivery, tiers, reference })),
    allocation: { stories: [{ fid: "F-248", eid: "E1.1", sprint: "S48" }] },
    backlog: "| F-248 | E1.1 | S48 | synthetic histogram | All | 1w | done |",
    currentSprint: "# Synthetic scope",
    scopePolicy: { decisions: [{ fid: "F-248", sprint: "S48", kind: "workflow", leaves: workflows.map(row => row.workflow) }] },
    invocations: [{ invocation: before.invocation, script: before.script, kind: "browser-candidate", args: [] }],
    viewerEvidence, referenceProfiles: [], referenceEvidence: [],
  };
}

test("joins both distinct native histogram actions and preserves unmeasured tiers", () => {
  validateInventory(catalogueFixture());
});

for (const [label, alter, reason] of [
  ["other control", value => { value.workflows[1].control = imageHistogramControl; }, /distinct local native panel/u],
  ["remote substitute", value => {
    value.workflows[1].sources = value.renderedRows[1].sources = ["dicomweb"];
    value.workflows[1].cases[0].source = value.viewerEvidence[1].source = "dicomweb";
  }, /distinct local native panel/u],
  ["another script", value => { value.invocations[0].script = "other.mjs"; }, /mismatched permanent named case/u],
  ["added arguments", value => { value.invocations[0].args = ["--selection"]; }, /without a graphics tier/u],
  ["claimed provider", value => { value.viewerEvidence[0].provider = "cpu"; }, /without a graphics tier/u],
  ["claimed tier", value => { value.viewerEvidence[1].tier = "C"; }, /missing successful named case/u],
  ["changed tier disclosure", value => {
    value.workflows[0].tiers.C = { state: "not-applicable", reason: "Synthetic claim." };
  }, /keeps tier C unmeasured/u],
  ["forced witness", value => { value.viewerEvidence[1].forced = true; }, /without a graphics tier/u],
  ["different acquisition", value => { value.viewerEvidence[0].runId = "9".repeat(32); }, /invalid physical/u],
  ["missing other action", value => {
    value.workflows.pop();
    value.renderedRows.pop();
    value.viewerEvidence.pop();
    value.scopePolicy.decisions[0].leaves.pop();
  }, /both native histogram actions/u],
  ["different physical bin", value => { value.viewerEvidence[0].routeWitness.first.heights[0] = 0; }, /invalid physical/u],
  ["changed held frame", value => { value.viewerEvidence[1].routeWitness.region.identity[3] = 1; }, /invalid physical/u],
  ["late deleted reply published", value => {
    value.viewerEvidence[1].routeWitness.afterRelease = value.viewerEvidence[1].routeWitness.region;
  }, /invalid physical/u],
]) {
  test(`catalogue refuses ${label}`, () => {
    const input = catalogueFixture();
    alter(input);
    assert.throws(() => validateInventory(input), reason);
  });
}
