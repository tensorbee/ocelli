import assert from "node:assert/strict";
import test from "node:test";
import { normalizeSegmentation } from "./segmentation-case-receipts.mjs";
import { receiptPrefix } from "./workflow-case-receipts.mjs";

const hex = "a".repeat(64);
const before = { tree: "a".repeat(40), runId: "b".repeat(32), invocation: "segmentation/rt-acquired",
  script: "examples/folder-viewer/tests/browser/segmentation.mjs", scriptSha256: hex,
  artifactDigest: hex, servedAssetsSha256: hex, binarySha256: hex };
const rgb = Array.from({ length: 12 }, (_, i) => [[0, 1, 2, 4, 6, 8, 9, 10].includes(i) ? 255 : 0, 0, 0]);
const canvas = (index, serial, outlined) => ({
  viewport: 0, load: 2, index, frame: 0, serial, sop: index === 0 ? "2.25.251111" : "2.25.251112",
  rgba: rgb.flatMap(([red]) => [outlined ? red : 0, 0, 0, 255]),
});
function row() {
  const { runId, invocation, binarySha256, servedAssetsSha256 } = before;
  return { runId, invocation, binarySha256, servedAssetsSha256, name: "acquired-rt-outline-clear",
    control: { selector: "#acquired-seg-apply", visible: true, enabled: true }, witness: {
      route: "native-acquired-canvas-2d",
      native: { revision: "1", previewRevision: "1", selection: "select 0 rt outline\nbase 0\npeer 0", source: "base 0",
        status: 200, channels: "3", extent: ["4", "3"], rgb: rgb.flat(), clearAction: "clear 1" },
      base: canvas(0, 2, false), ring: canvas(0, 3, true), retained: canvas(0, 3, true),
      refusalName: "seg-contour", refusalAction: "select 1 crossed outline\nbase 0\npeer 0",
      offPlane: canvas(1, 4, false), restored: canvas(0, 5, true), cleared: canvas(0, 6, false),
    } };
}
const stdout = (...rows) => rows.map(value => receiptPrefix + JSON.stringify(value)).join("\n");
const run = (value, options) => normalizeSegmentation(stdout(value), { before, after: before, status: 0, signal: null, ...options });

test("acquired RTSTRUCT settles only the local CPU case", () => {
  const { viewerEvidence, scopedObservations } = run(row());
  assert.deepEqual(scopedObservations, []);
  assert.equal(viewerEvidence.length, 1);
  assert.deepEqual(viewerEvidence.map(({ workflow, source, tier, provider, outcome }) =>
    [workflow, source, tier, provider, outcome]), [["segmentation-acquired-contour", "local", "C", "cpu", "observed"]]);
});

test("native reply must bind the selected source, exact RGB and held revision", () => {
  for (const patch of [{ source: "peer 0" }, { status: 304 }, { channels: "1" },
    { previewRevision: "2" }, { clearAction: "clear 2" }, { rgb: Array(36).fill(0) }]) {
    const entry = row();
    Object.assign(entry.witness.native, patch);
    assert.throws(() => run(entry));
  }
});

test("source generation, patient plane and canvas sequence cannot be substituted", () => {
  for (const patch of [{ load: 3 }, { serial: 3 }, { frame: 1 }, { index: 0 },
    { sop: "2.25.251111" }, { rgba: canvas(0, 4, true).rgba }]) {
    const entry = row();
    Object.assign(entry.witness.offPlane, patch);
    assert.throws(() => run(entry));
  }
});

test("the ordinary refusal must preserve the previously accepted contour", () => {
  for (const patch of [{ refusalName: "seg-stale" }, { refusalAction: "select 0 crossed outline\nbase 0\npeer 0" },
    { refusalAction: "select 1 rt outline\nbase 0\npeer 0" }, { retained: canvas(0, 4, false) }]) {
    const entry = row();
    Object.assign(entry.witness, patch);
    assert.throws(() => run(entry));
  }
});

test("duplicate, altered and failed invocation evidence refuses normalization", () => {
  const entry = row();
  assert.throws(() => run(entry, { status: 1 }));
  assert.throws(() => run(entry, { signal: "SIGINT" }));
  assert.throws(() => run(entry, { after: { ...before, artifactDigest: "b".repeat(64) } }));
  assert.throws(() => normalizeSegmentation(stdout(entry, entry), { status: 0, signal: null, before, after: before }));
  assert.throws(() => run({ ...entry, control: { ...entry.control, visible: false } }));
});
