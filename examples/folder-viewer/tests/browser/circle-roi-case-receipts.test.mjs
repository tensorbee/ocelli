/* global structuredClone */
import assert from "node:assert/strict";
import { test } from "node:test";
import { normalizeCircleRoi } from "./circle-roi-case-receipts.mjs";
import { receiptPrefix } from "./workflow-case-receipts.mjs";

const before = { invocation: "marks-tools/default", script: "examples/folder-viewer/tests/browser/marks-tools.mjs",
  runId: "a".repeat(32), tree: "b".repeat(40), binarySha256: "c".repeat(64), servedAssetsSha256: "d".repeat(64),
  artifactDigest: "e".repeat(64), scriptSha256: "f".repeat(64), acquisitionDigest: "1".repeat(64) };
const direct = { before, after: { ...before }, status: 0, signal: null };

function packet() {
  const frame = { source: "local", file: "7.1", filename: "etdrs-l.dcm", viewport: 0, frame: 0,
    generation: 7, series: "2.25.283020", shown: true, visibleCanvas2d: true, extent: [64, 48] };
  const result = { shape: "circle", frame: 0, calibration: { source: "pixel-spacing", row_mm: 0.5, column_mm: 0.5 },
    radius: { value: 1.5, unit: "mm", text: "1.5 mm" },
    area: { value: Math.PI * 2.25, unit: "mm²", text: "7.07 mm²" },
    stats: { count: 32, padding_excluded: 0, unit: "unspecified", mean: 120, min: 40, max: 200, sd: 80,
      text: "mean 120.0 unspecified, SD 80.0 unspecified, min 40 unspecified, max 200 unspecified" },
    draw: { kind: "ellipse", cx: 32, cy: 24, rx: 3, ry: 3 } };
  return { ...before, name: "folder-circle-native-statistics", control: { selector: "#tool-circle", visible: true, enabled: true },
    witness: { before: frame, after: { ...frame }, native: { status: 200, method: "POST", path: "/measure", file: frame.file,
      frame: "0", source: "held", shape: "circle", points: "32,24 35,24", result },
    mark: { type: "circle", count: 1, pending: false, error: "", visible: true, ellipse: [32, 24, 3, 3],
      label: "1.5 mm, 7.07 mm², mean 120.0 unspecified, SD 80.0 unspecified, min 40 unspecified, max 200 unspecified",
      result: structuredClone(result) } } };
}

const normalize = (row, binding = direct) => normalizeCircleRoi(receiptPrefix + JSON.stringify(row), binding);

test("a held Folder Circle ROI on the physical canvas and native measure qualifies only the local CPU leaf", () => {
  const result = normalize(packet());
  assert.deepEqual(result.scopedObservations, []);
  const [entry] = result.viewerEvidence;
  assert.deepEqual([entry.workflow, entry.control, entry.invocation, entry.source, entry.provider, entry.tier],
    ["roi-measurement-tools", "#tool-circle", "marks-tools/default", "local", "cpu", "C"]);
});

test("another file, native frame, geometry, modality results, or hidden SVG cannot qualify", () => {
  for (const [alter, error] of [
    [entry => { entry.witness.after.file = "7.2"; }, /retain its local image owner/],
    [entry => { entry.witness.native.source = "decoded"; }, /held Folder frame/],
    [entry => { entry.witness.native.frame = "1"; }, /held Folder frame/],
    [entry => { entry.witness.native.points = "32,24 35,22"; }, /missed its physical gesture/],
    [entry => { entry.witness.native.result.stats.count = 30; }, /deep-equal/],
    [entry => { entry.witness.native.result.stats.mean = 40; }, /deep-equal/],
    [entry => { entry.witness.mark.visible = false; }, /deep-equal/],
    [entry => { entry.witness.mark.ellipse[3] = 2; }, /visible SVG/],
    [entry => { entry.control.enabled = false; }, /Circle ROI action was not observed/],
  ]) {
    const row = packet();
    alter(row);
    assert.throws(() => normalize(row), error);
  }
  assert.throws(() => normalize(packet(), { ...direct, status: 1 }), /failed directly/);
});
